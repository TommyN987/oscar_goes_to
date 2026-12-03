//! The account use cases on real Postgres: choosing a display name (spec rules 1.6.2 and 3.1.3).

use adapters::postgres::PostgresStorage;
use application::account::{SetDisplayNameError, set_display_name};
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
