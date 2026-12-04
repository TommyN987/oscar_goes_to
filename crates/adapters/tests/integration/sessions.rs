//! The session use cases on real Postgres, with a clock the test sets.

use adapters::postgres::PostgresStorage;
use application::actor::Actor;
use application::admin_emails::AdminEmails;
use application::session::{SignInError, SignOutError, authenticate, sign_in, sign_out};
use application::session_token::SessionToken;
use domain::player::{DisplayName, IdentityClaims, Player, PlayerName};
use sqlx::PgPool;

use crate::support::FakeClock;

/// What the provider asserts about an account whose email it has verified.
fn identity(subject: &str, email: &str) -> IdentityClaims {
    IdentityClaims {
        subject: subject.into(),
        email: email.into(),
        email_verified: true,
        name: Some("Pat Player".into()),
    }
}

fn pat() -> IdentityClaims {
    identity("subject-pat", "pat@example.com")
}

/// Signs in on a device that presents no earlier session.
async fn sign_in_on_a_new_device(who: &IdentityClaims, storage: &PostgresStorage, clock: &FakeClock) -> SessionToken {
    sign_in(who.clone(), None, storage, clock).await.unwrap()
}

/// Who a request carrying `token` acts for, when no admin is configured.
async fn actor_of(token: &SessionToken, storage: &PostgresStorage, clock: &FakeClock) -> Actor {
    authenticate(Some(token), storage, clock, &AdminEmails::none())
        .await
        .unwrap()
}

fn player_of(actor: Actor) -> Player {
    match actor {
        Actor::Player(player) | Actor::Admin(player) => player,
        other => panic!("expected a signed-in player, found {other:?}"),
    }
}

#[sqlx::test]
async fn rule_3_2_4_a_session_is_valid_on_day_89_and_refused_on_day_91(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let used_on_day_89 = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let never_used_again = sign_in_on_a_new_device(&pat(), &storage, &clock).await;

    clock.go_to_day(89);
    assert!(matches!(
        actor_of(&used_on_day_89, &storage, &clock).await,
        Actor::Player(_)
    ));

    clock.go_to_day(91);
    assert_eq!(actor_of(&never_used_again, &storage, &clock).await, Actor::Anonymous);
    // The 90 days count from the last use, which for this session was day 89.
    assert!(matches!(
        actor_of(&used_on_day_89, &storage, &clock).await,
        Actor::Player(_)
    ));
}

#[sqlx::test]
async fn rule_3_2_4_a_session_has_ended_at_exactly_90_days(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let token = sign_in_on_a_new_device(&pat(), &storage, &clock).await;

    clock.go_to_day(90);

    assert_eq!(actor_of(&token, &storage, &clock).await, Actor::Anonymous);
}

#[sqlx::test]
async fn a_request_without_a_known_token_is_anonymous(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let never_issued = SessionToken::generate().unwrap();

    let without_a_token = authenticate(None, &storage, &clock, &AdminEmails::none())
        .await
        .unwrap();

    assert_eq!(without_a_token, Actor::Anonymous);
    assert_eq!(actor_of(&never_issued, &storage, &clock).await, Actor::Anonymous);
}

#[sqlx::test]
async fn rule_3_2_3_a_sign_in_ends_the_presented_session_and_no_other(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let phone = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let laptop_before = sign_in_on_a_new_device(&pat(), &storage, &clock).await;

    let laptop_after = sign_in(pat(), Some(&laptop_before), &storage, &clock).await.unwrap();

    assert_eq!(actor_of(&laptop_before, &storage, &clock).await, Actor::Anonymous);
    assert!(matches!(
        actor_of(&laptop_after, &storage, &clock).await,
        Actor::Player(_)
    ));
    assert!(matches!(actor_of(&phone, &storage, &clock).await, Actor::Player(_)));
}

/// Sign-out's part of spec rule 3.2.5. Deletion's part is in `account.rs` and `account_api.rs`,
/// and plan item P3.8 closes the rule with removal's.
#[sqlx::test]
async fn rule_3_2_5_sign_out_ends_all_of_the_players_sessions(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let pats_phone = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let pats_laptop = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let sam = identity("subject-sam", "sam@example.com");
    let sams_phone = sign_in_on_a_new_device(&sam, &storage, &clock).await;

    let pat_on_the_phone = actor_of(&pats_phone, &storage, &clock).await;
    sign_out(&pat_on_the_phone, &storage).await.unwrap();

    assert_eq!(actor_of(&pats_phone, &storage, &clock).await, Actor::Anonymous);
    assert_eq!(actor_of(&pats_laptop, &storage, &clock).await, Actor::Anonymous);
    assert!(matches!(
        actor_of(&sams_phone, &storage, &clock).await,
        Actor::Player(_)
    ));
}

/// The part of spec rule 3.3.1 that P3.2 can show; plan item P8.1 closes the rule.
#[sqlx::test]
async fn rule_3_3_1_sign_out_refuses_an_actor_who_is_not_a_player(database: PgPool) {
    let storage = PostgresStorage::new(database);

    let anonymous = sign_out(&Actor::Anonymous, &storage).await;
    let system = sign_out(&Actor::System, &storage).await;

    assert!(matches!(anonymous, Err(SignOutError::NotSignedIn(_))));
    assert!(matches!(system, Err(SignOutError::NotSignedIn(_))));
}

/// Spec rule 1.6.1 keys a player by a verified email; the refusal is the use case's, whoever built the claims.
#[sqlx::test]
async fn a_sign_in_with_an_unverified_email_is_refused_and_adds_no_player(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    let unverified = IdentityClaims {
        email_verified: false,
        ..pat()
    };

    let refused = sign_in(unverified, None, &storage, &FakeClock::on_day(0)).await;

    assert!(matches!(refused, Err(SignInError::UnverifiedEmail(_))));
    let players: i64 = sqlx::query_scalar("SELECT count(*) FROM players")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(players, 0);
}

#[sqlx::test]
async fn a_first_sign_in_adds_a_player_without_a_display_name(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);

    let token = sign_in_on_a_new_device(&pat(), &storage, &clock).await;

    let player = player_of(actor_of(&token, &storage, &clock).await);
    assert_eq!(player.email, "pat@example.com");
    assert_eq!(
        player.name,
        PlayerName::NotChosen {
            suggested: Some("Pat Player".into())
        }
    );
}

/// What spec rule 3.1.4 asks of storage. `google_sign_in::rule_3_1_4_…` proves the rule through the callback.
#[sqlx::test]
async fn a_later_sign_in_keeps_the_player_and_the_display_name_and_refreshes_the_email(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    let clock = FakeClock::on_day(0);
    let first = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    sqlx::query("UPDATE players SET display_name = 'Pat', display_name_key = 'pat', suggested_name = NULL")
        .execute(&database)
        .await
        .unwrap();

    let with_a_new_email = identity("subject-pat", "pat@example.org");
    let second = sign_in_on_a_new_device(&with_a_new_email, &storage, &clock).await;

    let on_the_first_device = player_of(actor_of(&first, &storage, &clock).await);
    let on_the_second_device = player_of(actor_of(&second, &storage, &clock).await);
    assert_eq!(on_the_first_device, on_the_second_device);
    assert_eq!(on_the_second_device.email, "pat@example.org");
    assert_eq!(
        on_the_second_device.name,
        PlayerName::Chosen(DisplayName::parse("Pat").unwrap())
    );
}

/// The part of spec rules 1.6.3 and 3.3.4 that needs no deploy: each call stands for a request,
/// and its admin status follows the configuration it is given. Plan item P3.10 closes both rules
/// on the deployed app; this test takes the name `rule_1_6_3_…` then, and the ledger line leaves.
#[sqlx::test]
async fn admin_rights_follow_the_configured_emails(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let token = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let pat_is_an_admin = AdminEmails::new(["someone@example.com", "Pat@Example.com"]);
    let pat_is_no_admin = AdminEmails::new(["someone@example.com"]);

    let under_the_first = authenticate(Some(&token), &storage, &clock, &pat_is_an_admin)
        .await
        .unwrap();
    let under_the_second = authenticate(Some(&token), &storage, &clock, &pat_is_no_admin)
        .await
        .unwrap();

    assert!(matches!(under_the_first, Actor::Admin(_)));
    assert!(matches!(under_the_second, Actor::Player(_)));
}

/// Two people share one browser: the second signs in while the first one's session is still presented.
#[sqlx::test]
async fn signing_in_as_another_player_ends_the_presented_session_and_no_other(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let pats_phone = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let shared_laptop_as_pat = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    let sam = identity("subject-sam", "sam@example.com");

    let shared_laptop_as_sam = sign_in(sam, Some(&shared_laptop_as_pat), &storage, &clock)
        .await
        .unwrap();

    assert_eq!(
        actor_of(&shared_laptop_as_pat, &storage, &clock).await,
        Actor::Anonymous
    );
    assert_eq!(
        player_of(actor_of(&shared_laptop_as_sam, &storage, &clock).await).email,
        "sam@example.com"
    );
    assert_eq!(
        player_of(actor_of(&pats_phone, &storage, &clock).await).email,
        "pat@example.com"
    );
}

/// A browser keeps presenting its cookie after the session behind it has ended.
#[sqlx::test]
async fn a_sign_in_that_presents_an_ended_session_succeeds(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let clock = FakeClock::on_day(0);
    let ended = sign_in_on_a_new_device(&pat(), &storage, &clock).await;
    sign_out(&actor_of(&ended, &storage, &clock).await, &storage)
        .await
        .unwrap();

    let again = sign_in(pat(), Some(&ended), &storage, &clock).await.unwrap();

    assert!(matches!(actor_of(&again, &storage, &clock).await, Actor::Player(_)));
    assert_eq!(actor_of(&ended, &storage, &clock).await, Actor::Anonymous);
}
