//! The game schema, probed with direct SQL: Postgres itself keeps each pick to the rules (spec rule 4.1.10).

use sqlx::PgPool;

use crate::support::violated_constraint;

/// A season with two categories, Best Picture with two nominees and Best Actor with one, and one player.
struct Seeded {
    player: i64,
    best_picture: i64,
    best_actor: i64,
    oppenheimer: i64,
    barbie: i64,
    murphy: i64,
}

async fn seeded(database: &PgPool) -> Seeded {
    sqlx::query("INSERT INTO seasons (ceremony, lock_at) VALUES (99, TIMESTAMPTZ '2027-03-14 23:00:00+00')")
        .execute(database)
        .await
        .unwrap();
    let film = |key: &'static str| async move {
        sqlx::query_scalar::<_, i64>("INSERT INTO films (ceremony, key, title) VALUES (99, $1, $1) RETURNING id")
            .bind(key)
            .fetch_one(database)
            .await
            .unwrap()
    };
    let oppenheimer_film = film("oppenheimer").await;
    let barbie_film = film("barbie").await;
    let category = |key: &'static str, position: i32, leads_with: &'static str| async move {
        sqlx::query_scalar::<_, i64>(
            "INSERT INTO categories (ceremony, key, name, position, leads_with) VALUES (99, $1, $1, $2, $3) RETURNING id",
        )
        .bind(key)
        .bind(position)
        .bind(leads_with)
        .fetch_one(database)
        .await
        .unwrap()
    };
    let best_picture = category("best-picture", 1, "film").await;
    let best_actor = category("best-actor", 2, "credit").await;
    let nominee = |category: i64, key: &'static str, position: i32, film: i64, credit: Option<&'static str>| async move {
        sqlx::query_scalar::<_, i64>(
            "INSERT INTO nominees (category_id, key, position, film_id, credit) VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(category)
        .bind(key)
        .bind(position)
        .bind(film)
        .bind(credit)
        .fetch_one(database)
        .await
        .unwrap()
    };
    let oppenheimer = nominee(best_picture, "oppenheimer", 1, oppenheimer_film, None).await;
    let barbie = nominee(best_picture, "barbie", 2, barbie_film, None).await;
    let murphy = nominee(
        best_actor,
        "cillian-murphy",
        1,
        oppenheimer_film,
        Some("Cillian Murphy"),
    )
    .await;
    let player = sqlx::query_scalar(
        "INSERT INTO players (google_subject, email, created_at)
         VALUES ('subject-pat', 'pat@example.com', TIMESTAMPTZ '2027-01-01 00:00:00+00') RETURNING id",
    )
    .fetch_one(database)
    .await
    .unwrap();
    Seeded {
        player,
        best_picture,
        best_actor,
        oppenheimer,
        barbie,
        murphy,
    }
}

async fn insert_pick(
    database: &PgPool,
    player: i64,
    category: i64,
    kind: &str,
    nominee: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO picks (player_id, category_id, kind, nominee_id) VALUES ($1, $2, $3, $4)")
        .bind(player)
        .bind(category)
        .bind(kind)
        .bind(nominee)
        .execute(database)
        .await
        .map(|_| ())
}

/// Rule 4.1.10's half for rule 1.2.1: a second will-win or should-win pick in one category is refused.
/// P6.1 closes 1.2.1 itself, where a second write replaces the first.
#[sqlx::test]
async fn rule_4_1_10_a_second_pick_of_one_kind_in_a_category_is_refused(database: PgPool) {
    let game = seeded(&database).await;
    insert_pick(&database, game.player, game.best_picture, "will_win", game.oppenheimer)
        .await
        .unwrap();
    insert_pick(&database, game.player, game.best_picture, "should_win", game.barbie)
        .await
        .unwrap();

    let second_will_win = insert_pick(&database, game.player, game.best_picture, "will_win", game.barbie).await;
    let second_should_win = insert_pick(
        &database,
        game.player,
        game.best_picture,
        "should_win",
        game.oppenheimer,
    )
    .await;

    assert_eq!(violated_constraint(second_will_win), "picks_pkey");
    assert_eq!(violated_constraint(second_should_win), "picks_pkey");
}

/// Rule 4.1.10's half for rule 1.2.2: a pick naming another category's nominee is refused.
#[sqlx::test]
async fn rule_4_1_10_a_pick_naming_another_categorys_nominee_is_refused(database: PgPool) {
    let game = seeded(&database).await;

    let murphy_for_best_picture = insert_pick(&database, game.player, game.best_picture, "will_win", game.murphy).await;

    assert_eq!(
        violated_constraint(murphy_for_best_picture),
        "picks_nominee_in_category_fkey"
    );
}

/// The two picks of a category are independent and may name one nominee (spec rule 1.2.3, which P2.3 owns).
#[sqlx::test]
async fn both_picks_of_a_category_may_name_one_nominee(database: PgPool) {
    let game = seeded(&database).await;

    insert_pick(&database, game.player, game.best_actor, "will_win", game.murphy)
        .await
        .unwrap();
    insert_pick(&database, game.player, game.best_actor, "should_win", game.murphy)
        .await
        .unwrap();
}

/// A pick is one of the two kinds; nothing else is stored as one.
#[sqlx::test]
async fn a_pick_of_another_kind_is_refused(database: PgPool) {
    let game = seeded(&database).await;

    let favorite = insert_pick(&database, game.player, game.best_actor, "favorite", game.murphy).await;

    assert_eq!(violated_constraint(favorite), "picks_kind_is_known");
}

/// A winner is a nominee of its result's category, as a pick is.
#[sqlx::test]
async fn a_winner_from_another_category_is_refused(database: PgPool) {
    let game = seeded(&database).await;
    let entry: i64 = sqlx::query_scalar(
        "INSERT INTO result_entries (category_id, recorded_at)
         VALUES ($1, TIMESTAMPTZ '2027-03-15 02:00:00+00') RETURNING id",
    )
    .bind(game.best_picture)
    .fetch_one(&database)
    .await
    .unwrap();

    let murphy_wins_best_picture =
        sqlx::query("INSERT INTO result_entry_winners (entry_id, category_id, nominee_id) VALUES ($1, $2, $3)")
            .bind(entry)
            .bind(game.best_picture)
            .bind(game.murphy)
            .execute(&database)
            .await;
    let murphy_filed_under_best_actor =
        sqlx::query("INSERT INTO result_entry_winners (entry_id, category_id, nominee_id) VALUES ($1, $2, $3)")
            .bind(entry)
            .bind(game.best_actor)
            .bind(game.murphy)
            .execute(&database)
            .await;

    assert_eq!(
        violated_constraint(murphy_wins_best_picture),
        "result_entry_winners_nominee_in_category_fkey"
    );
    assert_eq!(
        violated_constraint(murphy_filed_under_best_actor),
        "result_entry_winners_entry_category_fkey"
    );
}

/// Scores are derived on every read (spec rule 1.4.2), so no table, column or materialized view holds one.
/// A score column under another name fails the full column list of `rule_3_5_1_the_schema_holds_these_columns_and_no_other`.
#[sqlx::test]
async fn rule_1_4_2_no_table_or_column_stores_a_score(database: PgPool) {
    let scoring: Vec<String> = sqlx::query_scalar(
        "SELECT table_name || '.' || column_name FROM information_schema.columns
         WHERE table_schema = 'public' AND (column_name ~ '(score|point|rank)' OR table_name ~ '(score|point|rank)')",
    )
    .fetch_all(&database)
    .await
    .unwrap();

    let materialized_views: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_class JOIN pg_namespace ON pg_namespace.oid = relnamespace
         WHERE nspname = 'public' AND relkind = 'm'",
    )
    .fetch_one(&database)
    .await
    .unwrap();

    assert!(scoring.is_empty(), "{scoring:?}");
    assert_eq!(materialized_views, 0);
}

/// Each statement breaks one constraint of the season's own data, and is refused by it.
/// Import (P4.3) checks the season file first (spec rule 4.1.4); these hold for any other writer.
#[sqlx::test]
async fn a_season_row_breaking_its_constraints_is_refused(database: PgPool) {
    seeded(&database).await;
    let refusals = [
        (
            "INSERT INTO seasons (ceremony, lock_at) VALUES (0, now())",
            "seasons_ceremony_is_positive",
        ),
        (
            "INSERT INTO films (ceremony, key, title) VALUES (99, 'barbie', 'Barbie')",
            "films_key_unique",
        ),
        (
            "INSERT INTO films (ceremony, key, title) VALUES (99, 'Past Lives', 'Past Lives')",
            "films_key_format",
        ),
        (
            "INSERT INTO categories (ceremony, key, name, position, leads_with) VALUES (99, 'best-actor', 'x', 3, 'film')",
            "categories_key_unique",
        ),
        (
            "INSERT INTO categories (ceremony, key, name, position, leads_with) VALUES (99, 'best_song', 'x', 3, 'film')",
            "categories_key_format",
        ),
        (
            "INSERT INTO categories (ceremony, key, name, position, leads_with) VALUES (99, 'best-song', 'x', 3, 'song')",
            "categories_leads_with_is_known",
        ),
        (
            "INSERT INTO nominees (category_id, key, position, film_id)
             SELECT category_id, 'barbie', 3, film_id FROM nominees WHERE key = 'barbie'",
            "nominees_key_unique",
        ),
        (
            "INSERT INTO nominees (category_id, key, position, film_id)
             SELECT category_id, 'Barbie 2', 3, film_id FROM nominees WHERE key = 'barbie'",
            "nominees_key_format",
        ),
    ];

    for (statement, constraint) in refusals {
        assert_eq!(
            violated_constraint(sqlx::query(statement).execute(&database).await),
            constraint,
            "{statement}"
        );
    }
}

/// An import reorders categories and nominees by swapping positions in one transaction; a position
/// still held twice when the transaction ends is refused.
#[sqlx::test]
async fn positions_are_unique_when_a_transaction_ends(database: PgPool) {
    let game = seeded(&database).await;
    let mut swap = database.begin().await.unwrap();
    for (table, first, second) in [
        ("categories", game.best_picture, game.best_actor),
        ("nominees", game.oppenheimer, game.barbie),
    ] {
        let statement = format!("UPDATE {table} SET position = 3 - position WHERE id IN ($1, $2)");
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(first)
            .bind(second)
            .execute(&mut *swap)
            .await
            .unwrap();
    }
    swap.commit().await.unwrap();

    let two_first_categories = sqlx::query("UPDATE categories SET position = 1 WHERE id = $1")
        .bind(game.best_picture)
        .execute(&database)
        .await;
    let two_first_nominees = sqlx::query("UPDATE nominees SET position = 1 WHERE id = $1")
        .bind(game.oppenheimer)
        .execute(&database)
        .await;

    assert_eq!(violated_constraint(two_first_categories), "categories_position_unique");
    assert_eq!(violated_constraint(two_first_nominees), "nominees_position_unique");
}

/// Records a result for `category` with `winner`, and gives the seeded player a will-win pick of it.
async fn pick_and_win(database: &PgPool, game: &Seeded, category: i64, winner: i64) {
    insert_pick(database, game.player, category, "will_win", winner)
        .await
        .unwrap();
    sqlx::query(
        "WITH entry AS (
             INSERT INTO result_entries (category_id, recorded_at) VALUES ($1, TIMESTAMPTZ '2027-03-15 02:00:00+00')
             RETURNING id
         )
         INSERT INTO result_entry_winners (entry_id, category_id, nominee_id) SELECT id, $1, $2 FROM entry",
    )
    .bind(category)
    .bind(winner)
    .execute(database)
    .await
    .unwrap();
}

async fn count(database: &PgPool, query: &'static str) -> i64 {
    sqlx::query_scalar(query).fetch_one(database).await.unwrap()
}

/// A forced import that removes a nominee removes its picks and its wins with it (spec rule 4.1.6);
/// one that removes a category removes its nominees, their picks and the category's results.
#[sqlx::test]
async fn removing_a_nominee_or_a_category_removes_what_refers_to_it(database: PgPool) {
    let game = seeded(&database).await;
    pick_and_win(&database, &game, game.best_picture, game.oppenheimer).await;
    pick_and_win(&database, &game, game.best_actor, game.murphy).await;

    sqlx::query("DELETE FROM nominees WHERE id = $1")
        .bind(game.oppenheimer)
        .execute(&database)
        .await
        .unwrap();
    assert_eq!(
        count(&database, "SELECT count(*) FROM picks WHERE kind = 'will_win'").await,
        1
    );
    assert_eq!(count(&database, "SELECT count(*) FROM result_entry_winners").await, 1);

    sqlx::query("DELETE FROM categories WHERE id = $1")
        .bind(game.best_actor)
        .execute(&database)
        .await
        .unwrap();
    assert_eq!(count(&database, "SELECT count(*) FROM picks").await, 0);
    assert_eq!(count(&database, "SELECT count(*) FROM result_entry_winners").await, 0);
    assert_eq!(
        count(&database, "SELECT count(*) FROM result_entries").await,
        1,
        "Best Picture's entry stays, now with no winner; Best Actor's goes with its category"
    );
    assert_eq!(count(&database, "SELECT count(*) FROM nominees").await, 1);
}

/// A film goes only once no nominee uses it.
#[sqlx::test]
async fn a_film_a_nominee_uses_cannot_be_removed(database: PgPool) {
    seeded(&database).await;

    let removed = sqlx::query("DELETE FROM films WHERE key = 'oppenheimer'")
        .execute(&database)
        .await;

    assert_eq!(violated_constraint(removed), "nominees_film_id_fkey");
}
