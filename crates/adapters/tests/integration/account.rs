//! The account use cases on real Postgres: choosing a display name (spec rules 1.6.2 and 3.1.3)
//! and deleting the account (spec rule 1.6.6).

use adapters::postgres::PostgresStorage;
use application::account::{DeleteAccountError, SetDisplayNameError, delete_account, set_display_name};
use application::actor::Actor;
use application::admin_emails::AdminEmails;
use application::session::{authenticate, sign_in};
use application::session_token::SessionToken;
use domain::player::{DisplayName, DisplayNameError, IdentityClaims, PlayerName};
use sqlx::PgPool;

use crate::support::FakeClock;

/// The session of `subject` after a first sign-in, which offers `google_name` as a suggestion.
async fn first_sign_in(subject: &str, google_name: &str, storage: &PostgresStorage) -> SessionToken {
    let claims = IdentityClaims {
        subject: subject.into(),
        email: format!("{subject}@example.com"),
        email_verified: true,
        name: Some(google_name.into()),
    };
    sign_in(claims, None, storage, &FakeClock::on_day(0)).await.unwrap()
}

/// Who a request carrying `session` acts for.
async fn actor_of(session: &SessionToken, storage: &PostgresStorage) -> Actor {
    authenticate(Some(session), storage, &FakeClock::on_day(0), &AdminEmails::none())
        .await
        .unwrap()
}

/// What the player of `session` is called, as their next request reads it.
async fn name_of(session: &SessionToken, storage: &PostgresStorage) -> PlayerName {
    actor_of(session, storage).await.require_player().unwrap().name.clone()
}

fn chosen(name: &str) -> PlayerName {
    PlayerName::Chosen(DisplayName::parse(name).unwrap())
}

#[sqlx::test]
async fn rule_3_1_3_a_second_player_with_the_same_google_name_must_choose_another(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let first = first_sign_in("first", "Pat Player", &storage).await;
    let second = first_sign_in("second", "Pat Player", &storage).await;

    set_display_name(&actor_of(&first, &storage).await, "Pat Player", &storage)
        .await
        .unwrap();
    let refused = set_display_name(&actor_of(&second, &storage).await, "Pat Player", &storage).await;
    set_display_name(&actor_of(&second, &storage).await, "Pat P.", &storage)
        .await
        .unwrap();

    assert!(matches!(refused, Err(SetDisplayNameError::Taken)), "{refused:?}");
    assert_eq!(name_of(&first, &storage).await, chosen("Pat Player"));
    assert_eq!(name_of(&second, &storage).await, chosen("Pat P."));
}

#[sqlx::test]
async fn rule_1_6_2_a_display_name_differing_only_in_case_is_refused(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let pat = first_sign_in("pat", "Pat", &storage).await;
    let sam = first_sign_in("sam", "Sam", &storage).await;
    set_display_name(&actor_of(&pat, &storage).await, "Pat", &storage)
        .await
        .unwrap();

    let refused = set_display_name(&actor_of(&sam, &storage).await, "pAT", &storage).await;

    assert!(matches!(refused, Err(SetDisplayNameError::Taken)), "{refused:?}");
}

/// Rule 1.6.2's "editable": a player may change their own name, its case included.
#[sqlx::test]
async fn a_player_may_change_their_own_name_to_another_case(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let pat = first_sign_in("pat", "pat player", &storage).await;
    set_display_name(&actor_of(&pat, &storage).await, "pat player", &storage)
        .await
        .unwrap();

    set_display_name(&actor_of(&pat, &storage).await, "Pat Player", &storage)
        .await
        .unwrap();

    assert_eq!(name_of(&pat, &storage).await, chosen("Pat Player"));
}

/// Rule 6.5.2's bounds, which the domain tests in full, reach the use case.
#[sqlx::test]
async fn a_name_out_of_bounds_is_refused_and_nothing_is_stored(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let pat = first_sign_in("pat", "Pat", &storage).await;

    let empty = set_display_name(&actor_of(&pat, &storage).await, "  ", &storage).await;
    let too_long = set_display_name(&actor_of(&pat, &storage).await, &"x".repeat(41), &storage).await;

    assert!(
        matches!(empty, Err(SetDisplayNameError::Invalid(DisplayNameError::Empty))),
        "{empty:?}"
    );
    assert!(
        matches!(too_long, Err(SetDisplayNameError::Invalid(DisplayNameError::TooLong))),
        "{too_long:?}"
    );
    assert_eq!(
        name_of(&pat, &storage).await,
        PlayerName::NotChosen {
            suggested: Some("Pat".into())
        }
    );
}

#[sqlx::test]
async fn an_anonymous_actor_cannot_set_a_name(database: PgPool) {
    let storage = PostgresStorage::new(database);

    let refused = set_display_name(&Actor::Anonymous, "Pat", &storage).await;

    assert!(
        matches!(refused, Err(SetDisplayNameError::NotSignedIn(_))),
        "{refused:?}"
    );
}

/// A player removed after the request was authenticated, such as by the admin (spec rule 1.6.7), acts for nobody.
#[sqlx::test]
async fn a_player_removed_meanwhile_is_refused_as_not_signed_in(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    let pat = actor_of(&first_sign_in("pat", "Pat", &storage).await, &storage).await;
    sqlx::query("DELETE FROM players").execute(&database).await.unwrap();

    let refused = set_display_name(&pat, "Pat", &storage).await;

    assert!(
        matches!(refused, Err(SetDisplayNameError::NotSignedIn(_))),
        "{refused:?}"
    );
}

/// One column of a foreign key to `players`, as the catalog lists it: tables added later, such as picks,
/// join the list without a change here.
#[derive(Debug, sqlx::FromRow)]
struct ReferenceToPlayers {
    /// The referencing table and column, quoted as identifiers by `format('%I')`.
    table: String,
    column: String,
    /// The column of `players` it references.
    referenced: String,
    /// What deleting the player does to the referencing row: `c` deletes it, `n` nulls the column;
    /// any other action refuses to delete a player who has such rows.
    on_delete: String,
}

async fn references_to_players(database: &PgPool) -> Vec<ReferenceToPlayers> {
    sqlx::query_as(
        "SELECT format('%I', referencing.relname) AS table,
                format('%I', referencing_column.attname) AS column,
                referenced_column.attname::text AS referenced,
                foreign_key.confdeltype::text AS on_delete
         FROM pg_constraint foreign_key
         CROSS JOIN LATERAL unnest(foreign_key.conkey, foreign_key.confkey) AS pair (referencing, referenced)
         JOIN pg_class referencing ON referencing.oid = foreign_key.conrelid
         JOIN pg_attribute referencing_column
           ON referencing_column.attrelid = foreign_key.conrelid AND referencing_column.attnum = pair.referencing
         JOIN pg_attribute referenced_column
           ON referenced_column.attrelid = foreign_key.confrelid AND referenced_column.attnum = pair.referenced
         WHERE foreign_key.contype = 'f' AND foreign_key.confrelid = 'players'::regclass
         ORDER BY 1, 2",
    )
    .fetch_all(database)
    .await
    .unwrap()
}

/// The rows that reference `player`, counted per referencing column, and the player's own row.
async fn rows_referencing(player: i64, database: &PgPool) -> Vec<(String, i64)> {
    let mut counts = Vec::new();
    for ReferenceToPlayers { table, column, .. } in references_to_players(database).await {
        // The names come from the catalog, quoted as identifiers by `format('%I')`.
        let count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE {column} = $1"
        )))
        .bind(player)
        .fetch_one(database)
        .await
        .unwrap();
        counts.push((format!("{table}.{column}"), count));
    }
    let own: i64 = sqlx::query_scalar("SELECT count(*) FROM players WHERE id = $1")
        .bind(player)
        .fetch_one(database)
        .await
        .unwrap();
    counts.push(("players.id".into(), own));
    counts
}

/// Gives `player` a will-win pick, and a result they recorded as if the admin, in a season of one category.
async fn give_a_pick_and_a_recorded_result(player: i64, database: &PgPool) {
    sqlx::query(
        "WITH season AS (
             INSERT INTO seasons (ceremony, lock_at) VALUES (99, TIMESTAMPTZ '2027-03-14 23:00:00+00') RETURNING ceremony
         ), film AS (
             INSERT INTO films (ceremony, key, title) SELECT ceremony, 'oppenheimer', 'Oppenheimer' FROM season
             RETURNING id, ceremony
         ), category AS (
             INSERT INTO categories (ceremony, key, name, position, leads_with)
             SELECT ceremony, 'best-picture', 'Best Picture', 1, 'film' FROM film RETURNING id
         ), nominee AS (
             INSERT INTO nominees (category_id, key, position, film_id)
             SELECT category.id, 'oppenheimer', 1, film.id FROM category, film RETURNING id, category_id
         ), pick AS (
             INSERT INTO picks (player_id, category_id, kind, nominee_id)
             SELECT $1, category_id, 'will_win', id FROM nominee
         ), entry AS (
             INSERT INTO result_entries (category_id, recorded_at, recorded_by)
             SELECT category_id, TIMESTAMPTZ '2027-03-15 02:00:00+00', $1 FROM nominee RETURNING id, category_id
         )
         INSERT INTO result_entry_winners (entry_id, category_id, nominee_id)
         SELECT entry.id, entry.category_id, nominee.id FROM entry, nominee",
    )
    .bind(player)
    .execute(database)
    .await
    .unwrap();
}

#[sqlx::test]
async fn rule_1_6_6_after_deletion_no_row_references_the_player(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    let pat = first_sign_in("pat", "Pat", &storage).await;
    let sam = first_sign_in("sam", "Sam", &storage).await;
    let pat_acting = actor_of(&pat, &storage).await;
    let pat_id = pat_acting.require_player().unwrap().id.value();
    let sam_id = actor_of(&sam, &storage).await.require_player().unwrap().id.value();
    set_display_name(&pat_acting, "Pat", &storage).await.unwrap();
    give_a_pick_and_a_recorded_result(pat_id, &database).await;
    let before = rows_referencing(pat_id, &database).await;
    let sams_before = rows_referencing(sam_id, &database).await;

    delete_account(&pat_acting, &storage).await.unwrap();

    assert!(
        before.contains(&("sessions.player_id".into(), 1)),
        "the catalog lists the sessions, and Pat had one: {before:?}"
    );
    assert!(
        before.contains(&("picks.player_id".into(), 1)) && before.contains(&("result_entries.recorded_by".into(), 1)),
        "the catalog lists picks and the results log, and Pat had a row in each: {before:?}"
    );
    let after = rows_referencing(pat_id, &database).await;
    assert!(after.iter().all(|(_, count)| *count == 0), "{after:?}");
    // The log entry stays, with no one named as its author: spec rule 3.5.2's half, which P8.1 closes.
    let entries_without_an_author: i64 =
        sqlx::query_scalar("SELECT count(*) FROM result_entries WHERE recorded_by IS NULL")
            .fetch_one(&database)
            .await
            .unwrap();
    assert_eq!(entries_without_an_author, 1);
    assert_eq!(
        rows_referencing(sam_id, &database).await,
        sams_before,
        "another player is left alone"
    );
    // Every reference to a player, today's and any later table's, goes with the player whether or not
    // this test gave Pat a row under it: it references the player's ID, and deleting the player deletes or nulls it.
    for reference in references_to_players(&database).await {
        assert_eq!(reference.referenced, "id", "{reference:?}");
        assert!(["c", "n"].contains(&reference.on_delete.as_str()), "{reference:?}");
    }
}

/// Deletion's part of spec rule 3.2.5; plan item P3.8 closes the rule with removal's.
#[sqlx::test]
async fn rule_3_2_5_deleting_the_account_ends_all_of_the_players_sessions(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let phone = first_sign_in("pat", "Pat", &storage).await;
    let laptop = first_sign_in("pat", "Pat", &storage).await;

    delete_account(&actor_of(&phone, &storage).await, &storage)
        .await
        .unwrap();

    assert_eq!(actor_of(&phone, &storage).await, Actor::Anonymous);
    assert_eq!(actor_of(&laptop, &storage).await, Actor::Anonymous);
}

/// Deletion does not block the Google account, as removal does (spec rule 1.6.7): signing in again starts over.
#[sqlx::test]
async fn a_deleted_player_who_signs_in_again_starts_at_the_name_step(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let pat = first_sign_in("pat", "Pat", &storage).await;
    set_display_name(&actor_of(&pat, &storage).await, "Pat", &storage)
        .await
        .unwrap();
    delete_account(&actor_of(&pat, &storage).await, &storage).await.unwrap();

    let again = first_sign_in("pat", "Pat", &storage).await;

    assert_eq!(
        name_of(&again, &storage).await,
        PlayerName::NotChosen {
            suggested: Some("Pat".into())
        }
    );
}

#[sqlx::test]
async fn an_anonymous_actor_cannot_delete_an_account(database: PgPool) {
    let storage = PostgresStorage::new(database);

    let refused = delete_account(&Actor::Anonymous, &storage).await;

    assert!(
        matches!(refused, Err(DeleteAccountError::NotSignedIn(_))),
        "{refused:?}"
    );
}
