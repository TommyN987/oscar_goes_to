//! The ballot use cases on real Postgres: get my ballot, and set or clear one pick
//! (spec rules 4.2.18, 1.2.1, 1.2.6 and 1.6.4, plan decision D7, and finding 2.4 of the P4.3 review).

use adapters::postgres::PostgresStorage;
use application::account::set_display_name;
use application::actor::{Actor, PlayerRefusal};
use application::admin_emails::AdminEmails;
use application::ballot::{ReadBallotError, SetPickError, read_my_ballot, set_pick};
use application::season_import::{ImportMode, import_season};
use application::session::{authenticate, sign_in};
use application::session_token::SessionToken;
use application::storage::PickWrite;
use domain::ballot::{PickKind, PickRefusal};
use domain::player::IdentityClaims;
use domain::season::{CategoryKey, NomineeKey, Season};
use domain::time::UtcInstant;
use sqlx::PgPool;

use crate::openapi_walk::assert_no_ballot_operation_takes_a_players_id;
use crate::support::{FakeClock, the_98th, the_99th};

/// 2027-03-14 23:00 UTC: the lock of the 98th as these tests store it, a year after its real one.
const LOCK: UtcInstant = UtcInstant::from_millis_since_epoch(1_805_065_200_000);
/// A day well before `LOCK`.
const BEFORE_THE_LOCK: i64 = 20_000;

/// The 98th, with its nominees, locking at `LOCK`, so it is Open before then.
fn open_season() -> Season {
    let the_98th = the_98th();
    Season::new(
        the_98th.ceremony_number(),
        LOCK,
        the_98th.films().to_vec(),
        the_98th.categories().to_vec(),
    )
    .unwrap()
}

async fn stored(season: &Season, storage: &PostgresStorage) {
    import_season(season, ImportMode::Apply, storage).await.unwrap();
}

fn claims(subject: &str) -> IdentityClaims {
    IdentityClaims {
        subject: subject.into(),
        email: format!("{subject}@example.com"),
        email_verified: true,
        name: Some(format!("{subject} on Google")),
    }
}

/// `subject`, signed in, with the display name `subject` unless `named` is false; `admin` is the admin.
async fn actor(subject: &str, named: bool, storage: &PostgresStorage) -> Actor {
    let clock = FakeClock::on_day(BEFORE_THE_LOCK);
    let session: SessionToken = sign_in(claims(subject), None, storage, &clock).await.unwrap();
    let admins = AdminEmails::new(["admin@example.com".to_owned()]);
    let actor = authenticate(Some(&session), storage, &clock, &admins).await.unwrap();
    if !named {
        return actor;
    }
    set_display_name(&actor, subject, storage).await.unwrap();
    authenticate(Some(&session), storage, &clock, &admins).await.unwrap()
}

fn write(category: &str, kind: PickKind, nominee: Option<&str>) -> PickWrite {
    PickWrite {
        category: CategoryKey::parse(category).unwrap(),
        kind,
        nominee: nominee.map(|key| NomineeKey::parse(key).unwrap()),
    }
}

/// The nominee `actor` has picked of `kind` in `category`, as their ballot reads it back.
async fn picked(actor: &Actor, category: &str, kind: PickKind, storage: &PostgresStorage) -> Option<String> {
    read_my_ballot(actor, storage)
        .await
        .unwrap()
        .ballot
        .pick(&CategoryKey::parse(category).unwrap(), kind)
        .map(|nominee| nominee.as_str().to_owned())
}

#[sqlx::test]
async fn rule_4_2_18_a_pick_of_a_nominee_of_its_category_is_saved_and_can_be_cleared(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let clock = FakeClock::on_day(BEFORE_THE_LOCK);

    set_pick(
        &pat,
        write("directing", PickKind::WillWin, Some("ryan-coogler")),
        &storage,
        &clock,
    )
    .await
    .unwrap();
    assert_eq!(
        picked(&pat, "directing", PickKind::WillWin, &storage).await.as_deref(),
        Some("ryan-coogler")
    );
    assert_eq!(read_my_ballot(&pat, &storage).await.unwrap().ceremony, 98);

    set_pick(&pat, write("directing", PickKind::WillWin, None), &storage, &clock)
        .await
        .unwrap();
    assert_eq!(picked(&pat, "directing", PickKind::WillWin, &storage).await, None);
}

#[sqlx::test]
async fn rule_1_2_1_a_second_write_replaces_the_first(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let clock = FakeClock::on_day(BEFORE_THE_LOCK);
    set_pick(
        &pat,
        write("directing", PickKind::ShouldWin, Some("josh-safdie")),
        &storage,
        &clock,
    )
    .await
    .unwrap();

    for nominee in ["ryan-coogler", "paul-thomas-anderson"] {
        set_pick(
            &pat,
            write("directing", PickKind::WillWin, Some(nominee)),
            &storage,
            &clock,
        )
        .await
        .unwrap();
    }

    assert_eq!(
        picked(&pat, "directing", PickKind::WillWin, &storage).await.as_deref(),
        Some("paul-thomas-anderson")
    );
    assert_eq!(
        picked(&pat, "directing", PickKind::ShouldWin, &storage)
            .await
            .as_deref(),
        Some("josh-safdie")
    );
}

#[sqlx::test]
async fn rule_4_2_18_a_write_from_the_lock_on_is_refused_as_locked(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let clock = FakeClock::at(LOCK.earlier_by_millis(1));
    set_pick(
        &pat,
        write("directing", PickKind::WillWin, Some("ryan-coogler")),
        &storage,
        &clock,
    )
    .await
    .unwrap();

    clock.set(LOCK);
    let refused = set_pick(&pat, write("directing", PickKind::WillWin, None), &storage, &clock).await;

    assert!(
        matches!(refused, Err(SetPickError::Refused(PickRefusal::Locked))),
        "{refused:?}"
    );
    assert_eq!(
        picked(&pat, "directing", PickKind::WillWin, &storage).await.as_deref(),
        Some("ryan-coogler")
    );
}

#[sqlx::test]
async fn rule_4_2_18_a_season_without_nominees_is_not_open(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&the_99th(), &storage).await;
    let pat = actor("pat", true, &storage).await;

    let refused = set_pick(
        &pat,
        write("best-picture", PickKind::WillWin, Some("anything")),
        &storage,
        &FakeClock::on_day(BEFORE_THE_LOCK),
    )
    .await;

    assert!(
        matches!(refused, Err(SetPickError::Refused(PickRefusal::NotOpen))),
        "{refused:?}"
    );
}

#[sqlx::test]
async fn rule_4_2_18_a_nominee_of_another_category_or_an_unknown_category_is_an_invalid_pick(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let clock = FakeClock::on_day(BEFORE_THE_LOCK);

    let elsewhere = set_pick(
        &pat,
        write("directing", PickKind::WillWin, Some("sinners")),
        &storage,
        &clock,
    )
    .await;
    let nowhere = set_pick(&pat, write("best-stunts", PickKind::WillWin, None), &storage, &clock).await;

    assert!(
        matches!(elsewhere, Err(SetPickError::Refused(PickRefusal::NomineeNotInCategory))),
        "{elsewhere:?}"
    );
    assert!(
        matches!(nowhere, Err(SetPickError::Refused(PickRefusal::NoSuchCategory))),
        "{nowhere:?}"
    );
    assert!(read_my_ballot(&pat, &storage).await.unwrap().ballot.is_empty());
}

#[sqlx::test]
async fn rule_4_2_18_a_write_without_a_session_is_refused(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;

    let write_refused = set_pick(
        &Actor::Anonymous,
        write("directing", PickKind::WillWin, Some("ryan-coogler")),
        &storage,
        &FakeClock::on_day(BEFORE_THE_LOCK),
    )
    .await;
    let read_refused = read_my_ballot(&Actor::Anonymous, &storage).await;

    assert!(
        matches!(
            write_refused,
            Err(SetPickError::NotPlaying(PlayerRefusal::NotSignedIn(_)))
        ),
        "{write_refused:?}"
    );
    assert!(
        matches!(
            read_refused,
            Err(ReadBallotError::NotPlaying(PlayerRefusal::NotSignedIn(_)))
        ),
        "{read_refused:?}"
    );
}

/// Rule 1.2.6, as amended on 2026-12-06: no ballot operation takes a player's ID, and each answers with the caller's
/// own picks.
#[sqlx::test]
async fn rule_1_2_6_no_ballot_operation_takes_a_players_id_and_each_player_reads_only_their_own_picks(
    database: PgPool,
) {
    assert_no_ballot_operation_takes_a_players_id();
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let sam = actor("sam", true, &storage).await;
    let clock = FakeClock::on_day(BEFORE_THE_LOCK);
    set_pick(
        &pat,
        write("directing", PickKind::WillWin, Some("ryan-coogler")),
        &storage,
        &clock,
    )
    .await
    .unwrap();

    assert!(read_my_ballot(&sam, &storage).await.unwrap().ballot.is_empty());
    assert_eq!(
        picked(&pat, "directing", PickKind::WillWin, &storage).await.as_deref(),
        Some("ryan-coogler")
    );
}

/// Rule 1.6.4, as amended on 2026-12-06: no ballot operation takes a player's ID, and the admin plays too, their
/// ballot answering with their own picks only.
#[sqlx::test]
async fn rule_1_6_4_no_ballot_operation_takes_a_players_id_and_the_admin_reads_only_their_own_picks(database: PgPool) {
    assert_no_ballot_operation_takes_a_players_id();
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let admin = actor("admin", true, &storage).await;
    assert!(admin.is_admin());
    let clock = FakeClock::on_day(BEFORE_THE_LOCK);
    set_pick(
        &pat,
        write("directing", PickKind::WillWin, Some("ryan-coogler")),
        &storage,
        &clock,
    )
    .await
    .unwrap();

    set_pick(
        &admin,
        write("directing", PickKind::WillWin, Some("josh-safdie")),
        &storage,
        &clock,
    )
    .await
    .unwrap();

    assert_eq!(
        picked(&admin, "directing", PickKind::WillWin, &storage)
            .await
            .as_deref(),
        Some("josh-safdie")
    );
    assert_eq!(
        picked(&pat, "directing", PickKind::WillWin, &storage).await.as_deref(),
        Some("ryan-coogler")
    );
}

#[sqlx::test]
async fn decision_d7_a_player_without_a_display_name_neither_reads_nor_writes_a_ballot(database: PgPool) {
    let storage = PostgresStorage::new(database);
    stored(&open_season(), &storage).await;
    let nameless = actor("pat", false, &storage).await;

    let read = read_my_ballot(&nameless, &storage).await;
    let written = set_pick(
        &nameless,
        write("directing", PickKind::WillWin, Some("ryan-coogler")),
        &storage,
        &FakeClock::on_day(BEFORE_THE_LOCK),
    )
    .await;

    assert!(
        matches!(
            read,
            Err(ReadBallotError::NotPlaying(PlayerRefusal::DisplayNameRequired))
        ),
        "{read:?}"
    );
    assert!(
        matches!(
            written,
            Err(SetPickError::NotPlaying(PlayerRefusal::DisplayNameRequired))
        ),
        "{written:?}"
    );
}

#[sqlx::test]
async fn without_a_season_there_is_no_ballot_to_read_or_write(database: PgPool) {
    let storage = PostgresStorage::new(database);
    let pat = actor("pat", true, &storage).await;

    let read = read_my_ballot(&pat, &storage).await;
    let written = set_pick(
        &pat,
        write("directing", PickKind::WillWin, None),
        &storage,
        &FakeClock::on_day(BEFORE_THE_LOCK),
    )
    .await;

    assert!(matches!(read, Err(ReadBallotError::NoSeason)), "{read:?}");
    assert!(matches!(written, Err(SetPickError::NoSeason)), "{written:?}");
}

/// Finding 2.4 of the P4.3 review: a write waits for an import holding the season's row, then checks the lock
/// instant the import left, so it never commits against a lock moved earlier.
#[sqlx::test]
async fn a_write_waiting_on_an_import_that_moves_the_lock_earlier_is_refused_as_locked(database: PgPool) {
    let storage = PostgresStorage::new(database.clone());
    stored(&open_season(), &storage).await;
    let pat = actor("pat", true, &storage).await;
    let import = {
        let mut transaction = database.begin().await.unwrap();
        sqlx::query("SELECT ceremony FROM seasons WHERE ceremony = 98 FOR UPDATE")
            .execute(&mut *transaction)
            .await
            .unwrap();
        sqlx::query("UPDATE seasons SET lock_at = TIMESTAMPTZ '2020-01-01 00:00:00+00' WHERE ceremony = 98")
            .execute(&mut *transaction)
            .await
            .unwrap();
        transaction
    };

    let writing = tokio::spawn(async move {
        set_pick(
            &pat,
            write("directing", PickKind::WillWin, Some("ryan-coogler")),
            &storage,
            &FakeClock::on_day(BEFORE_THE_LOCK),
        )
        .await
    });
    until_a_session_waits_for_a_lock(&database).await;
    import.commit().await.unwrap();
    let written = writing.await.unwrap();

    assert!(
        matches!(written, Err(SetPickError::Refused(PickRefusal::Locked))),
        "{written:?}"
    );
}

async fn until_a_session_waits_for_a_lock(database: &PgPool) {
    for _ in 0..5000 {
        let waiting: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND wait_event_type = 'Lock'",
        )
        .fetch_one(database)
        .await
        .unwrap();
        if waiting > 0 {
            return;
        }
    }
    panic!("no session waited for a lock");
}
