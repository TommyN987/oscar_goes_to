//! The import against Postgres (spec rules 4.1.2, 4.1.3, 4.1.5, 4.1.6, 4.1.7, 4.1.11, 1.1.6, 1.1.7 and 1.1.8):
//! what it writes, what a dry run reports, and what a removal in use needs.

use adapters::import_command::report_text;
use adapters::postgres::PostgresStorage;
use application::season_import::{ImportError, ImportMode, ImportReport, import_season};
use domain::results::Results;
use domain::season::{Category, CategoryKey, Film, NomineeKey, Phase, Season};
use domain::seed_diff::NomineeUse;
use domain::time::UtcInstant;
use sqlx::{AssertSqlSafe, PgPool};

use crate::support::{the_98th, the_99th};

/// 2026-12-05 00:00 UTC: after the 98th's lock, before the 99th's.
const TODAY: UtcInstant = UtcInstant::from_millis_since_epoch(1_796_428_800_000);
/// 2027-03-14 23:00 UTC, the 99th's lock.
const NEXT_MARCH: UtcInstant = UtcInstant::from_millis_since_epoch(1_805_065_200_000);

/// `season` with its films and categories edited, and its lock replaced if `lock` is given; its nominations date is kept.
fn edited(season: &Season, lock: Option<UtcInstant>, edit: impl FnOnce(&mut Vec<Film>, &mut Vec<Category>)) -> Season {
    let mut films = season.films().to_vec();
    let mut categories = season.categories().to_vec();
    edit(&mut films, &mut categories);
    Season::new(
        season.ceremony_number(),
        lock.unwrap_or(season.lock_instant()),
        films,
        categories,
    )
    .unwrap()
    .with_nominations_on(season.nominations_on())
}

fn category_mut<'a>(categories: &'a mut [Category], key: &str) -> &'a mut Category {
    categories
        .iter_mut()
        .find(|category| category.key.as_str() == key)
        .unwrap()
}

fn without_nominee(categories: &mut [Category], category: &str, nominee: &str) {
    category_mut(categories, category)
        .nominees
        .retain(|kept| kept.key.as_str() != nominee);
}

fn nominee_ref(category: &str, nominee: &str) -> (CategoryKey, NomineeKey) {
    (
        CategoryKey::parse(category).unwrap(),
        NomineeKey::parse(nominee).unwrap(),
    )
}

async fn import(season: &Season, mode: ImportMode, database: &PgPool) -> Result<ImportReport, ImportError> {
    import_season(season, mode, &PostgresStorage::new(database.clone())).await
}

async fn apply(season: &Season, database: &PgPool) -> ImportReport {
    import(season, ImportMode::Apply, database).await.unwrap()
}

/// The season as stored, read by a dry run of `season` over it.
async fn stored(season: &Season, database: &PgPool) -> Season {
    import(season, ImportMode::DryRun, database)
        .await
        .unwrap()
        .stored
        .unwrap()
}

async fn a_player(subject: &str, database: &PgPool) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO players (google_subject, email, created_at)
         VALUES ($1, $1 || '@example.com', TIMESTAMPTZ '2026-02-01 00:00:00+00') RETURNING id",
    )
    .bind(subject)
    .fetch_one(database)
    .await
    .unwrap()
}

async fn pick(player: i64, category: &str, nominee: &str, kind: &str, database: &PgPool) {
    sqlx::query(
        "INSERT INTO picks (player_id, category_id, kind, nominee_id)
         SELECT $1, categories.id, $4, nominees.id
         FROM categories JOIN nominees ON nominees.category_id = categories.id
         WHERE categories.key = $2 AND nominees.key = $3",
    )
    .bind(player)
    .bind(category)
    .bind(nominee)
    .bind(kind)
    .execute(database)
    .await
    .unwrap();
}

/// Records a result entry of `category` naming `winners`, as the admin's results page will (spec rule 1.3.5).
async fn record(category: &str, winners: &[&str], database: &PgPool) {
    sqlx::query(
        "WITH entry AS (
             INSERT INTO result_entries (category_id, recorded_at)
             SELECT id, TIMESTAMPTZ '2026-03-16 02:00:00+00' FROM categories WHERE key = $1
             RETURNING id, category_id
         )
         INSERT INTO result_entry_winners (entry_id, category_id, nominee_id)
         SELECT entry.id, entry.category_id, nominees.id
         FROM entry JOIN nominees ON nominees.category_id = entry.category_id
         WHERE nominees.key = ANY($2)",
    )
    .bind(category)
    .bind(winners)
    .execute(database)
    .await
    .unwrap();
}

/// Every row of the game's tables, as text: two snapshots are equal when nothing was written in between.
async fn snapshot(database: &PgPool) -> Vec<String> {
    let mut rows = Vec::new();
    for table in [
        "seasons",
        "films",
        "categories",
        "nominees",
        "picks",
        "result_entries",
        "result_entry_winners",
    ] {
        let query = format!("SELECT coalesce(json_agg(t ORDER BY t::text)::text, '[]') FROM {table} t");
        rows.push(
            sqlx::query_scalar(AssertSqlSafe(query))
                .fetch_one(database)
                .await
                .unwrap(),
        );
    }
    rows
}

/// The picks, by the keys of their category and nominee and by their kind.
async fn picks(database: &PgPool) -> Vec<(String, String, String)> {
    sqlx::query_as(
        "SELECT categories.key, nominees.key, picks.kind
         FROM picks JOIN categories ON categories.id = picks.category_id JOIN nominees ON nominees.id = picks.nominee_id
         ORDER BY 1, 2, 3",
    )
    .fetch_all(database)
    .await
    .unwrap()
}

#[sqlx::test]
async fn rule_4_1_7_a_season_without_nominees_imports_and_is_upcoming(database: PgPool) {
    let report = apply(&the_99th(), &database).await;

    assert!(report.written);
    assert!(report.stored.is_none());
    let stored_99th = stored(&the_99th(), &database).await;
    assert_eq!(stored_99th, the_99th());
    assert_eq!(stored_99th.phase(TODAY, &Results::default()), Phase::Upcoming);
}

#[sqlx::test]
async fn rule_4_1_5_a_dry_run_writes_nothing_and_reports_what_would_change(database: PgPool) {
    let before = snapshot(&database).await;
    let first = import(&the_98th(), ImportMode::DryRun, &database).await.unwrap();

    assert!(!first.written);
    assert!(first.stored.is_none());
    assert_eq!(first.diff.films.added.len(), 50);
    assert_eq!(first.diff.categories.added.len(), 24);
    assert_eq!(first.diff.nominees.added.len(), 125);
    assert_eq!(snapshot(&database).await, before);
    let printed = report_text(&the_98th(), &first, ImportMode::DryRun);
    for line in [
        "Season 98 is new. It locks at 2026-03-15T23:00:00Z.",
        "Films added (50): a-friend-of-dorothy, all-the-empty-rooms, ",
        "Categories added (24): best-picture, directing, ",
        "Nominees added (125): best-picture/bugonia, best-picture/f1, ",
        "Dry run: nothing was written. Run again with --apply to write it.",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }

    apply(&the_98th(), &database).await;
    let stored_98th = snapshot(&database).await;
    let corrected = edited(&the_98th(), Some(NEXT_MARCH), |films, categories| {
        films
            .iter_mut()
            .find(|film| film.key.as_str() == "sinners")
            .unwrap()
            .title = "Sinners (2025)".into();
        without_nominee(categories, "sound", "sirat");
        categories.swap(0, 1);
    });
    let second = import(&corrected, ImportMode::DryRun, &database).await.unwrap();

    assert!(!second.written);
    assert_eq!(second.stored, Some(the_98th()));
    assert_eq!(second.diff.lock_instant, Some((the_98th().lock_instant(), NEXT_MARCH)));
    assert_eq!(
        second.diff.films.changed,
        [domain::season::FilmKey::parse("sinners").unwrap()]
    );
    assert_eq!(second.diff.nominees.removed, [nominee_ref("sound", "sirat")]);
    assert!(second.diff.categories.reordered);
    assert_eq!(snapshot(&database).await, stored_98th);
    let printed = report_text(&corrected, &second, ImportMode::DryRun);
    for line in [
        "Season 98 is already stored.",
        "The lock moves from 2026-03-15T23:00:00Z to 2027-03-14T23:00:00Z.",
        "Films changed (1): sinners\n",
        "Nominees removed (1): sound/sirat\n",
        "Categories reordered.",
    ] {
        assert!(printed.contains(line), "{line}\n{printed}");
    }
    assert!(!printed.contains("added ("), "{printed}");
}

#[sqlx::test]
/// Also rule 4.1.2's done-condition: a changed film title, category name, credit and song title each keep their picks.
async fn rule_1_1_7_a_corrected_title_name_or_credit_keeps_its_picks(database: PgPool) {
    apply(&the_98th(), &database).await;
    let pat = a_player("pat", &database).await;
    pick(pat, "actor-leading", "michael-b-jordan", "will_win", &database).await;
    pick(pat, "best-picture", "sinners", "should_win", &database).await;
    pick(pat, "original-song", "golden", "will_win", &database).await;
    let picks_before: Vec<(i64, i64, String, i64)> = sqlx::query_as("SELECT * FROM picks ORDER BY 1, 2, 3")
        .fetch_all(&database)
        .await
        .unwrap();
    let corrected = edited(&the_98th(), None, |films, categories| {
        films
            .iter_mut()
            .find(|film| film.key.as_str() == "sinners")
            .unwrap()
            .title = "Sinners (2025)".into();
        let jordan = category_mut(categories, "actor-leading")
            .nominees
            .iter_mut()
            .find(|nominee| nominee.key.as_str() == "michael-b-jordan")
            .unwrap();
        jordan.credited = Some("Michael Bakari Jordan".into());
        category_mut(categories, "actor-leading").name = "Best Actor in a Leading Role".into();
        let golden = category_mut(categories, "original-song")
            .nominees
            .iter_mut()
            .find(|nominee| nominee.key.as_str() == "golden")
            .unwrap();
        golden.title = Some("Golden (Huntrix)".into());
    });

    let report = apply(&corrected, &database).await;

    assert!(report.written && report.deletions.is_empty());
    assert_eq!(
        report.diff.categories.changed,
        [CategoryKey::parse("actor-leading").unwrap()]
    );
    assert_eq!(
        report.diff.nominees.changed,
        [
            nominee_ref("actor-leading", "michael-b-jordan"),
            nominee_ref("original-song", "golden")
        ]
    );
    let picks_after: Vec<(i64, i64, String, i64)> = sqlx::query_as("SELECT * FROM picks ORDER BY 1, 2, 3")
        .fetch_all(&database)
        .await
        .unwrap();
    assert_eq!(picks_after, picks_before);
    assert_eq!(stored(&corrected, &database).await, corrected);
}

#[sqlx::test]
async fn rule_4_1_2_a_changed_key_is_a_removal_and_an_addition(database: PgPool) {
    apply(&the_98th(), &database).await;
    let pat = a_player("pat", &database).await;
    pick(pat, "actor-leading", "michael-b-jordan", "will_win", &database).await;
    let before = snapshot(&database).await;
    let renamed = edited(&the_98th(), None, |_, categories| {
        let jordan = category_mut(categories, "actor-leading")
            .nominees
            .iter_mut()
            .find(|nominee| nominee.key.as_str() == "michael-b-jordan")
            .unwrap();
        jordan.key = NomineeKey::parse("michael-jordan").unwrap();
    });

    let Err(ImportError::NeedsForce(report)) = import(&renamed, ImportMode::Apply, &database).await else {
        panic!("a renamed nominee with a pick is a removal in use");
    };

    assert_eq!(
        report.diff.nominees.removed,
        [nominee_ref("actor-leading", "michael-b-jordan")]
    );
    assert_eq!(
        report.diff.nominees.added,
        [nominee_ref("actor-leading", "michael-jordan")]
    );
    assert!(report.diff.nominees.changed.is_empty());
    assert_eq!(snapshot(&database).await, before);
}

#[sqlx::test]
async fn rule_1_1_8_removing_a_nominee_with_picks_fails_without_force(database: PgPool) {
    apply(&the_98th(), &database).await;
    let pat = a_player("pat", &database).await;
    let sam = a_player("sam", &database).await;
    pick(pat, "actor-leading", "ethan-hawke", "will_win", &database).await;
    pick(sam, "actor-leading", "ethan-hawke", "should_win", &database).await;
    pick(sam, "actor-leading", "wagner-moura", "will_win", &database).await;
    let before = snapshot(&database).await;
    let without_hawke = edited(&the_98th(), None, |_, categories| {
        without_nominee(categories, "actor-leading", "ethan-hawke");
    });
    let expected = [(
        nominee_ref("actor-leading", "ethan-hawke"),
        NomineeUse { picks: 2, wins: 0 },
    )];

    let Err(ImportError::NeedsForce(refused)) = import(&without_hawke, ImportMode::Apply, &database).await else {
        panic!("removing a nominee with picks needs force");
    };
    assert!(!refused.written);
    assert_eq!(refused.deletions.nominees, expected);
    assert_eq!(snapshot(&database).await, before);
    let printed = report_text(&without_hawke, &refused, ImportMode::Apply);
    assert!(
        printed.contains("Removing actor-leading/ethan-hawke deletes 2 picks.\n"),
        "{printed}"
    );
    assert!(
        printed.contains("Nothing was written") && printed.contains("--force"),
        "{printed}"
    );

    let forced = import(&without_hawke, ImportMode::ForcedApply, &database)
        .await
        .unwrap();

    assert!(forced.written);
    assert!(report_text(&without_hawke, &forced, ImportMode::ForcedApply).ends_with("Written.\n"));
    assert_eq!(forced.deletions.nominees, expected);
    assert_eq!(
        picks(&database).await,
        [("actor-leading".into(), "wagner-moura".into(), "will_win".into())]
    );
    assert_eq!(stored(&without_hawke, &database).await, without_hawke);
}

#[sqlx::test]
async fn rule_4_1_6_removing_a_category_with_results_needs_force_and_reports_what_it_deletes(database: PgPool) {
    apply(&the_98th(), &database).await;
    record("sound", &["frankenstein"], &database).await;
    record("sound", &["f1"], &database).await;
    let before = snapshot(&database).await;
    let without_sound = edited(&the_98th(), None, |_, categories| {
        categories.retain(|category| category.key.as_str() != "sound");
    });

    let Err(ImportError::NeedsForce(refused)) = import(&without_sound, ImportMode::Apply, &database).await else {
        panic!("removing a category with results needs force");
    };
    assert_eq!(
        refused.deletions.categories,
        [(CategoryKey::parse("sound").unwrap(), 2)]
    );
    assert_eq!(
        refused.deletions.nominees,
        [
            (nominee_ref("sound", "f1"), NomineeUse { picks: 0, wins: 1 }),
            (nominee_ref("sound", "frankenstein"), NomineeUse { picks: 0, wins: 1 }),
        ]
    );
    assert_eq!(snapshot(&database).await, before);
    let printed = report_text(&without_sound, &refused, ImportMode::Apply);
    assert!(
        printed.contains("Removing category sound deletes 2 result entries."),
        "{printed}"
    );

    let forced = import(&without_sound, ImportMode::ForcedApply, &database)
        .await
        .unwrap();

    assert!(forced.written);
    let entries: i64 = sqlx::query_scalar("SELECT count(*) FROM result_entries")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(entries, 0);
}

/// Finding 2.3 of the P4.1 review: removing a winner from a category that stays deletes its wins,
/// which can leave an entry reading as cleared, so it needs force and is counted.
#[sqlx::test]
async fn removing_a_winner_from_a_kept_category_needs_force(database: PgPool) {
    apply(&the_98th(), &database).await;
    record("casting", &["one-battle-after-another"], &database).await;
    let without_the_winner = edited(&the_98th(), None, |_, categories| {
        without_nominee(categories, "casting", "one-battle-after-another");
    });

    let Err(ImportError::NeedsForce(refused)) = import(&without_the_winner, ImportMode::Apply, &database).await else {
        panic!("removing a winner needs force");
    };

    assert_eq!(
        refused.deletions.nominees,
        [(
            nominee_ref("casting", "one-battle-after-another"),
            NomineeUse { picks: 0, wins: 1 }
        )]
    );
    assert!(refused.deletions.categories.is_empty());
    let printed = report_text(&without_the_winner, &refused, ImportMode::Apply);
    assert!(
        printed.contains("Removing casting/one-battle-after-another deletes its win in 1 result entry.\n"),
        "{printed}"
    );

    import(&without_the_winner, ImportMode::ForcedApply, &database)
        .await
        .unwrap();

    let (entries, wins): (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM result_entries), (SELECT count(*) FROM result_entry_winners)")
            .fetch_one(&database)
            .await
            .unwrap();
    assert_eq!((entries, wins), (1, 0), "the entry stays, and reads as cleared");
}

/// A film whose key changes is a new film: its nominees move to it and the old film goes, with no force needed,
/// since the nominees keep their keys and their picks.
#[sqlx::test]
async fn a_rekeyed_film_takes_its_nominees_and_the_old_film_goes(database: PgPool) {
    apply(&the_98th(), &database).await;
    let pat = a_player("pat", &database).await;
    pick(pat, "sound", "f1", "will_win", &database).await;
    let rekeyed = edited(&the_98th(), None, |films, categories| {
        let f1 = films.iter_mut().find(|film| film.key.as_str() == "f1").unwrap();
        f1.key = domain::season::FilmKey::parse("f1-the-movie").unwrap();
        for nominee in categories.iter_mut().flat_map(|category| category.nominees.iter_mut()) {
            if nominee.film.as_str() == "f1" {
                nominee.film = domain::season::FilmKey::parse("f1-the-movie").unwrap();
            }
        }
    });

    let report = apply(&rekeyed, &database).await;

    assert!(report.written);
    assert_eq!(stored(&rekeyed, &database).await, rekeyed);
    let old_film: i64 = sqlx::query_scalar("SELECT count(*) FROM films WHERE key = 'f1'")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(old_film, 0);
    assert_eq!(
        picks(&database).await,
        [("sound".into(), "f1".into(), "will_win".into())]
    );
}

#[sqlx::test]
async fn an_apply_that_changes_nothing_writes_nothing(database: PgPool) {
    apply(&the_98th(), &database).await;
    let before = snapshot(&database).await;

    let report = apply(&the_98th(), &database).await;

    assert!(!report.written);
    assert!(report.diff.is_empty());
    assert!(report_text(&the_98th(), &report, ImportMode::Apply).ends_with("Nothing changes.\nNothing to write.\n"));
    assert_eq!(snapshot(&database).await, before);
}

/// Waits until some other session on this database waits for a lock.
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

/// A pick being made while the import reads is counted once it commits, so removing its nominee still needs force:
/// the import locks the nominees before it counts their picks.
#[sqlx::test]
async fn a_pick_being_made_during_an_import_is_counted(database: PgPool) {
    apply(&the_98th(), &database).await;
    let pat = a_player("pat", &database).await;
    let mut picking = database.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO picks (player_id, category_id, kind, nominee_id)
         SELECT $1, categories.id, 'will_win', nominees.id
         FROM categories JOIN nominees ON nominees.category_id = categories.id
         WHERE categories.key = 'actor-leading' AND nominees.key = 'ethan-hawke'",
    )
    .bind(pat)
    .execute(&mut *picking)
    .await
    .unwrap();
    let without_hawke = edited(&the_98th(), None, |_, categories| {
        without_nominee(categories, "actor-leading", "ethan-hawke");
    });
    let importing = {
        let database = database.clone();
        tokio::spawn(async move { import(&without_hawke, ImportMode::Apply, &database).await })
    };

    until_a_session_waits_for_a_lock(&database).await;
    picking.commit().await.unwrap();

    assert!(matches!(importing.await.unwrap(), Err(ImportError::NeedsForce(_))));
    assert_eq!(picks(&database).await.len(), 1);
}

/// Two imports of one ceremony run one after the other, so the second sees what the first wrote,
/// even when no season was stored as both began.
#[sqlx::test]
async fn two_first_imports_of_one_ceremony_run_one_after_the_other(database: PgPool) {
    let the_98th = the_98th();
    let mut first = database.begin().await.unwrap();
    // The first import, held open: it has written a 98th with one nominee, and a pick has been made on it.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('season import'), 98)")
        .execute(&mut *first)
        .await
        .unwrap();
    sqlx::query("INSERT INTO seasons (ceremony, lock_at) VALUES (98, TIMESTAMPTZ '2026-03-15 23:00:00+00')")
        .execute(&mut *first)
        .await
        .unwrap();
    sqlx::query("INSERT INTO films (ceremony, key, title) VALUES (98, 'oppenheimer', 'Oppenheimer')")
        .execute(&mut *first)
        .await
        .unwrap();
    let pat = a_player("pat", &database).await;
    sqlx::query(
        "WITH category AS (
             INSERT INTO categories (ceremony, key, name, position, leads_with)
             VALUES (98, 'actor-leading', 'Actor in a Leading Role', 1, 'credit') RETURNING id
         ), nominee AS (
             INSERT INTO nominees (category_id, key, position, film_id, credit)
             SELECT category.id, 'cillian-murphy', 1, films.id, 'Cillian Murphy' FROM category, films
             WHERE films.key = 'oppenheimer'
             RETURNING id, category_id
         )
         INSERT INTO picks (player_id, category_id, kind, nominee_id) SELECT $1, category_id, 'will_win', id FROM nominee",
    )
    .bind(pat)
    .execute(&mut *first)
    .await
    .unwrap();
    let second = {
        let database = database.clone();
        tokio::spawn(async move { import(&the_98th, ImportMode::Apply, &database).await })
    };

    until_a_session_waits_for_a_lock(&database).await;
    first.commit().await.unwrap();

    let Err(ImportError::NeedsForce(refused)) = second.await.unwrap() else {
        panic!("the second import sees the first's season, whose pick it would delete");
    };
    assert!(refused.stored.is_some());
    assert_eq!(picks(&database).await.len(), 1);
}

/// Spec rule 4.1.11 in storage: the date the file carries is written, and a new one is reported with the old one.
#[sqlx::test]
async fn rule_4_1_11_the_nominations_date_is_written_and_its_change_reported(database: PgPool) {
    let undated = the_99th().with_nominations_on(None);
    let first = apply(&undated, &database).await;
    assert!(!report_text(&undated, &first, ImportMode::Apply).contains("nominations"));

    let dated = the_99th();
    let report = apply(&dated, &database).await;

    assert_eq!(report.diff.nominations_on, Some((None, dated.nominations_on())));
    assert_eq!(stored(&dated, &database).await.nominations_on(), dated.nominations_on());
    assert!(
        report_text(&dated, &report, ImportMode::Apply)
            .contains("The nominations date changes from none to 2027-01-21.\n")
    );
    let again = apply(&dated, &database).await;
    assert!(again.diff.is_empty());
}

/// Spec rule 4.1.5 for the date: a dry run reports its change and writes nothing.
#[sqlx::test]
async fn a_dry_run_reports_a_new_nominations_date_and_writes_nothing(database: PgPool) {
    let undated = the_99th().with_nominations_on(None);
    apply(&undated, &database).await;
    let before = snapshot(&database).await;

    let report = import(&the_99th(), ImportMode::DryRun, &database).await.unwrap();

    assert!(
        report_text(&the_99th(), &report, ImportMode::DryRun)
            .contains("The nominations date changes from none to 2027-01-21.\n")
    );
    assert_eq!(snapshot(&database).await, before);
    assert_eq!(stored(&undated, &database).await.nominations_on(), None);
}

/// A new season's report gives its nominations date beside its lock.
#[sqlx::test]
async fn a_new_season_reports_its_nominations_date(database: PgPool) {
    let report = import(&the_99th(), ImportMode::DryRun, &database).await.unwrap();

    assert!(report_text(&the_99th(), &report, ImportMode::DryRun).starts_with(
        "Season 99 is new. It locks at 2027-03-14T23:00:00Z. Its nominations are announced on 2027-01-21.\n"
    ));
}

#[sqlx::test]
async fn rule_1_1_6_a_new_lock_changes_the_phase_and_leaves_picks_untouched(database: PgPool) {
    apply(&the_98th(), &database).await;
    let pat = a_player("pat", &database).await;
    pick(pat, "directing", "ryan-coogler", "will_win", &database).await;
    let picks_before = picks(&database).await;
    assert_eq!(
        stored(&the_98th(), &database).await.phase(TODAY, &Results::default()),
        Phase::Locked
    );
    let moved = edited(&the_98th(), Some(NEXT_MARCH), |_, _| {});

    let report = apply(&moved, &database).await;

    assert_eq!(report.diff.lock_instant, Some((the_98th().lock_instant(), NEXT_MARCH)));
    assert_eq!(
        stored(&moved, &database).await.phase(TODAY, &Results::default()),
        Phase::Open
    );
    assert_eq!(picks(&database).await, picks_before);
}

#[sqlx::test]
async fn rule_4_1_3_an_import_that_fails_halfway_changes_nothing(database: PgPool) {
    apply(&the_98th(), &database).await;
    let before = snapshot(&database).await;
    // The nominees are written after the season, the films and the categories, so this fails the import halfway.
    sqlx::raw_sql(
        "CREATE FUNCTION refuse_nominees() RETURNS trigger LANGUAGE plpgsql AS $$
         BEGIN RAISE EXCEPTION 'nominees refused by the test'; END $$;
         CREATE TRIGGER refuse_nominees BEFORE INSERT OR UPDATE ON nominees
         FOR EACH ROW EXECUTE FUNCTION refuse_nominees();",
    )
    .execute(&database)
    .await
    .unwrap();
    let changed = edited(&the_98th(), Some(NEXT_MARCH), |films, categories| {
        films
            .iter_mut()
            .find(|film| film.key.as_str() == "sinners")
            .unwrap()
            .title = "Sinners (2025)".into();
        category_mut(categories, "sound").name = "Best Sound".into();
    });

    let outcome = import(&changed, ImportMode::Apply, &database).await;

    assert!(matches!(outcome, Err(ImportError::Storage(_))), "{outcome:?}");
    assert_eq!(snapshot(&database).await, before);
}
