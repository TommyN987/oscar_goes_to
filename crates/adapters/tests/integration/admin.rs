//! The admin's player use cases on real Postgres: list players and remove a player
//! (spec rules 4.8.8.1, 4.8.8.3, 3.2.5 and 3.3.3, and the removal half of 1.6.7 and 3.5.3).

use adapters::postgres::PostgresStorage;
use application::account::set_display_name;
use application::actor::Actor;
use application::actor::AdminRefusal;
use application::admin::{
    ListBlockedAccountsError, ListPlayersError, RemovePlayerError, list_blocked_accounts, list_players, remove_player,
};
use application::admin_emails::AdminEmails;
use application::clock::Clock;
use application::session::{SignInError, authenticate, sign_in};
use application::session_token::SessionToken;
use application::storage::ListedPlayer;
use domain::player::{IdentityClaims, PlayerId};
use sqlx::PgPool;

use crate::support::FakeClock;

const ADMIN: &str = "admin";

fn claims(subject: &str) -> IdentityClaims {
    IdentityClaims {
        subject: subject.into(),
        email: format!("{subject}@example.com"),
        email_verified: true,
        name: Some(format!("{subject} on Google")),
    }
}

fn admins() -> AdminEmails {
    AdminEmails::new([format!("{ADMIN}@example.com")])
}

/// The session of `subject` after signing in on `day`. The admin chooses a display name, as an admin without one
/// may run none of these use cases (plan decision D7); the other players keep Google's name unchosen.
async fn signed_in(subject: &str, day: i64, storage: &PostgresStorage) -> SessionToken {
    let session = sign_in(claims(subject), None, storage, &FakeClock::on_day(day))
        .await
        .unwrap();
    if subject == ADMIN {
        set_display_name(&actor_of(&session, storage).await, "The Admin", storage)
            .await
            .unwrap();
    }
    session
}

/// Who a request carrying `session` acts for, with `admin@example.com` configured as the admin.
async fn actor_of(session: &SessionToken, storage: &PostgresStorage) -> Actor {
    authenticate(Some(session), storage, &FakeClock::on_day(9), &admins())
        .await
        .unwrap()
}

async fn id_of(session: &SessionToken, storage: &PostgresStorage) -> PlayerId {
    actor_of(session, storage).await.require_player().unwrap().id
}

async fn listed_emails(admin: &Actor, storage: &PostgresStorage) -> Vec<String> {
    list_players(admin, storage)
        .await
        .unwrap()
        .into_iter()
        .map(|player| player.email)
        .collect()
}

#[sqlx::test]
async fn rule_4_8_8_1_every_player_is_listed_once_newest_first(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let admin = signed_in(ADMIN, 0, &storage).await;
    let pat = signed_in("pat", 2, &storage).await;
    signed_in("sam", 1, &storage).await;
    // A second sign-in refreshes the player; it does not list them twice or move them.
    signed_in("sam", 3, &storage).await;
    let admin = actor_of(&admin, &storage).await;

    let listed = list_players(&admin, &storage).await.unwrap();

    assert_eq!(
        listed.iter().map(|player| player.email.as_str()).collect::<Vec<_>>(),
        ["pat@example.com", "sam@example.com", "admin@example.com"]
    );
    let first = &listed[0];
    assert_eq!(first.id, id_of(&pat, &storage).await);
    assert_eq!(first.display_name, None);
    assert_eq!(first.joined_at, FakeClock::on_day(2).now());
}

#[sqlx::test]
async fn rule_3_3_3_only_the_admin_lists_or_removes_players(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let pat = signed_in("pat", 0, &storage).await;
    let sam = signed_in("sam", 0, &storage).await;
    let player = actor_of(&pat, &storage).await;
    let sam_id = id_of(&sam, &storage).await;

    let listed_by_a_player = list_players(&player, &storage).await;
    let listed_by_nobody = list_players(&Actor::Anonymous, &storage).await;
    let removed_by_a_player = remove_player(&player, sam_id, &storage, &FakeClock::on_day(1)).await;
    let removed_by_nobody = remove_player(&Actor::Anonymous, sam_id, &storage, &FakeClock::on_day(1)).await;
    let blocked_listed_by_a_player = list_blocked_accounts(&player, &storage).await;

    assert!(
        matches!(
            listed_by_a_player,
            Err(ListPlayersError::Refused(AdminRefusal::NotAdmin))
        ),
        "{listed_by_a_player:?}"
    );
    assert!(
        matches!(
            listed_by_nobody,
            Err(ListPlayersError::Refused(AdminRefusal::NotSignedIn(_)))
        ),
        "{listed_by_nobody:?}"
    );
    assert!(
        matches!(
            removed_by_a_player,
            Err(RemovePlayerError::Refused(AdminRefusal::NotAdmin))
        ),
        "{removed_by_a_player:?}"
    );
    assert!(
        matches!(
            removed_by_nobody,
            Err(RemovePlayerError::Refused(AdminRefusal::NotSignedIn(_)))
        ),
        "{removed_by_nobody:?}"
    );
    assert!(
        matches!(
            blocked_listed_by_a_player,
            Err(ListBlockedAccountsError::Refused(AdminRefusal::NotAdmin))
        ),
        "{blocked_listed_by_a_player:?}"
    );
    assert!(
        actor_of(&sam, &storage).await.require_player().is_ok(),
        "the player is still there"
    );
}

#[sqlx::test]
async fn rule_4_8_8_3_the_admin_cannot_remove_themself(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let session = signed_in(ADMIN, 0, &storage).await;
    let admin = actor_of(&session, &storage).await;
    let own_id = id_of(&session, &storage).await;

    let refused = remove_player(&admin, own_id, &storage, &FakeClock::on_day(1)).await;

    assert!(matches!(refused, Err(RemovePlayerError::Themself)), "{refused:?}");
    assert_eq!(listed_emails(&admin, &storage).await, ["admin@example.com"]);
    assert!(
        sign_in(claims(ADMIN), None, &storage, &FakeClock::on_day(2))
            .await
            .is_ok()
    );
}

/// Rule 1.6.7's removal and block. Its done-condition also asks that the player vanish from the leaderboard,
/// which plan item P9.1 builds and proves.
#[sqlx::test]
async fn removal_deletes_the_player_and_refuses_their_next_sign_in(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let admin = actor_of(&signed_in(ADMIN, 0, &storage).await, &storage).await;
    let pat = signed_in("pat", 1, &storage).await;
    let pat_id = id_of(&pat, &storage).await;

    remove_player(&admin, pat_id, &storage, &FakeClock::on_day(2))
        .await
        .unwrap();
    let next_sign_in = sign_in(claims("pat"), None, &storage, &FakeClock::on_day(3)).await;

    assert!(matches!(next_sign_in, Err(SignInError::Blocked)), "{next_sign_in:?}");
    // The refused sign-in wrote nothing: the player is not added back.
    assert_eq!(listed_emails(&admin, &storage).await, ["admin@example.com"]);
}

#[sqlx::test]
async fn a_blocked_account_is_refused_whatever_email_google_now_gives_it(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let admin = actor_of(&signed_in(ADMIN, 0, &storage).await, &storage).await;
    let pat_id = id_of(&signed_in("pat", 1, &storage).await, &storage).await;
    remove_player(&admin, pat_id, &storage, &FakeClock::on_day(2))
        .await
        .unwrap();

    let renamed = IdentityClaims {
        email: "pat.new@example.com".into(),
        ..claims("pat")
    };
    let other_account_same_email = IdentityClaims {
        email: "pat@example.com".into(),
        ..claims("someone-else")
    };

    let blocked = sign_in(renamed, None, &storage, &FakeClock::on_day(3)).await;
    let allowed = sign_in(other_account_same_email, None, &storage, &FakeClock::on_day(3)).await;

    // Google's subject keys the block, as it keys the player (spec rule 1.6.1).
    assert!(matches!(blocked, Err(SignInError::Blocked)), "{blocked:?}");
    assert!(allowed.is_ok(), "{allowed:?}");
}

#[sqlx::test]
async fn rule_3_2_5_removal_ends_every_session_of_the_player(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let admin = actor_of(&signed_in(ADMIN, 0, &storage).await, &storage).await;
    let phone = signed_in("pat", 1, &storage).await;
    let laptop = signed_in("pat", 1, &storage).await;
    let pat_id = id_of(&phone, &storage).await;

    remove_player(&admin, pat_id, &storage, &FakeClock::on_day(2))
        .await
        .unwrap();

    assert_eq!(actor_of(&phone, &storage).await, Actor::Anonymous);
    assert_eq!(actor_of(&laptop, &storage).await, Actor::Anonymous);
}

#[sqlx::test]
async fn removing_a_player_who_is_gone_says_so(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let admin = actor_of(&signed_in(ADMIN, 0, &storage).await, &storage).await;
    let pat_id = id_of(&signed_in("pat", 1, &storage).await, &storage).await;
    remove_player(&admin, pat_id, &storage, &FakeClock::on_day(2))
        .await
        .unwrap();

    let again = remove_player(&admin, pat_id, &storage, &FakeClock::on_day(3)).await;

    assert!(matches!(again, Err(RemovePlayerError::NoSuchPlayer)), "{again:?}");
}

#[sqlx::test]
async fn the_listing_shows_a_chosen_display_name(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let session = signed_in(ADMIN, 0, &storage).await;
    let admin = actor_of(&session, &storage).await;
    application::account::set_display_name(&admin, "Tommy", &storage)
        .await
        .unwrap();

    let listed: Vec<ListedPlayer> = list_players(&admin, &storage).await.unwrap();

    assert_eq!(listed[0].display_name.as_ref().map(|name| name.as_str()), Some("Tommy"));
}

/// A sign-in that reaches the store while a removal of the same account is under way waits for it, and is refused.
/// Without the wait, its player would be added back after the removal, with a session, despite the block.
/// The removal is played by hand: the lock that `delete_and_block_player` takes, then the block it writes.
#[sqlx::test]
async fn a_sign_in_during_the_removal_of_its_account_waits_for_it_and_is_refused(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    signed_in("pat", 1, &storage).await;
    let mut removal = database.begin().await.unwrap();
    // The key removal and sign-in share: the account's Google subject.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind("pat")
        .execute(&mut *removal)
        .await
        .unwrap();

    let signing_in = tokio::spawn(async move { sign_in(claims("pat"), None, &storage, &FakeClock::on_day(3)).await });
    // Until the sign-in has either ended or waits on the removal's lock.
    loop {
        let waiting: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_locks WHERE locktype = 'advisory' AND NOT granted)")
                .fetch_one(&database)
                .await
                .unwrap();
        if waiting || signing_in.is_finished() {
            break;
        }
        tokio::task::yield_now().await;
    }
    sqlx::query("DELETE FROM players WHERE google_subject = $1")
        .bind("pat")
        .execute(&mut *removal)
        .await
        .unwrap();
    sqlx::query("INSERT INTO blocked_accounts (google_subject, email, removed_at) VALUES ($1, $2, now())")
        .bind("pat")
        .bind("pat@example.com")
        .execute(&mut *removal)
        .await
        .unwrap();
    removal.commit().await.unwrap();

    let outcome = signing_in.await.unwrap();
    assert!(matches!(outcome, Err(SignInError::Blocked)), "{outcome:?}");
}

#[sqlx::test]
async fn rule_4_8_8_4_a_removed_player_appears_in_the_blocked_list_newest_first(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let admin = actor_of(&signed_in(ADMIN, 0, &storage).await, &storage).await;
    let pat_id = id_of(&signed_in("pat", 1, &storage).await, &storage).await;
    let sam_id = id_of(&signed_in("sam", 1, &storage).await, &storage).await;
    assert_eq!(list_blocked_accounts(&admin, &storage).await.unwrap(), []);

    remove_player(&admin, sam_id, &storage, &FakeClock::on_day(2))
        .await
        .unwrap();
    remove_player(&admin, pat_id, &storage, &FakeClock::on_day(3))
        .await
        .unwrap();
    let blocked = list_blocked_accounts(&admin, &storage).await.unwrap();

    assert_eq!(
        blocked
            .iter()
            .map(|account| (account.email.as_str(), account.removed_at))
            .collect::<Vec<_>>(),
        [
            ("pat@example.com", FakeClock::on_day(3).now()),
            ("sam@example.com", FakeClock::on_day(2).now())
        ]
    );
}
