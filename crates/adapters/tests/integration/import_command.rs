//! `gold-ballot import` as a process: a file that is not a valid season exits non-zero with a named error
//! (spec rule 4.1.4), before the database is reached.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

use sqlx::ConnectOptions;

const HEAD: &str = "ceremony = 99\nlock = 2027-03-14T19:00:00-04:00\n";

fn film(key: &str, title: &str) -> String {
    format!("\n[[films]]\nkey = \"{key}\"\ntitle = \"{title}\"\n")
}

fn category(key: &str, name: &str, leads_with: &str) -> String {
    format!("\n[[categories]]\nkey = \"{key}\"\nname = \"{name}\"\nleads_with = \"{leads_with}\"\n")
}

fn nominee(key: &str, film: &str, extra: &str) -> String {
    format!("\n[[categories.nominees]]\nkey = \"{key}\"\nfilm = \"{film}\"\n{extra}")
}

/// Writes `text` to a file named `name` in a folder of its own, and runs the import on it without a database.
fn import(case: &str, name: &str, text: &str) -> Output {
    let folder = std::env::temp_dir().join(format!("gold-ballot-import-{}-{case}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    let file: PathBuf = folder.join(name);
    fs::write(&file, text).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_gold-ballot"))
        .arg("import")
        .arg(&file)
        .arg("--apply")
        .env_remove("DATABASE_URL")
        .output()
        .unwrap();
    fs::remove_dir_all(&folder).unwrap();
    output
}

#[test]
fn rule_4_1_4_each_violation_exits_non_zero_with_a_named_error() {
    let a = film("a", "A");
    let picture = category("picture", "Best Picture", "film");
    let nominee_a = nominee("a", "a", "");
    let cases = [
        ("no-categories", format!("{HEAD}{a}"), "the season has no categories"),
        (
            "repeated-film-key",
            format!("{HEAD}{a}{a}{picture}{nominee_a}"),
            "two films have the key `a`",
        ),
        (
            "blank-film-title",
            format!("{HEAD}{}{picture}{nominee_a}", film("a", "")),
            "film `a` has no title",
        ),
        (
            "unused-film",
            format!("{HEAD}{a}{}{picture}{nominee_a}", film("b", "B")),
            "no nominee names the film `b`",
        ),
        (
            "repeated-category-key",
            format!("{HEAD}{a}{picture}{nominee_a}{picture}{nominee_a}"),
            "two categories have the key `picture`",
        ),
        (
            "blank-category-name",
            format!("{HEAD}{a}{}{nominee_a}", category("picture", "", "film")),
            "category `picture` has no name",
        ),
        (
            "repeated-nominee-key",
            format!("{HEAD}{a}{picture}{nominee_a}{nominee_a}"),
            "category `picture` has two nominees with the key `a`",
        ),
        (
            "unknown-film",
            format!("{HEAD}{a}{picture}{nominee_a}{}", nominee("z", "z", "")),
            "names the film `z`, which is not listed",
        ),
        (
            "missing-credit",
            format!("{HEAD}{a}{}{nominee_a}", category("actor", "Actor", "credited")),
            "nominee `a` in category `actor` needs a credit",
        ),
        (
            "blank-credit",
            format!("{HEAD}{a}{picture}{}", nominee("a", "a", "credited = \"\"\n")),
            "nominee `a` in category `picture` has an empty credit",
        ),
        (
            "blank-nominee-title",
            format!("{HEAD}{a}{picture}{}", nominee("a", "a", "title = \"\"\n")),
            "nominee `a` in category `picture` has an empty title",
        ),
        (
            "nominees-in-some-categories",
            format!(
                "{HEAD}{a}{picture}{nominee_a}{}",
                category("director", "Directing", "film")
            ),
            "these have none: director",
        ),
        ("malformed", format!("ceremony = 99\nlock = \n{picture}"), "line 2: "),
        (
            "not-a-key",
            format!(
                "{HEAD}{a}{}{nominee_a}",
                category("Best Picture", "Best Picture", "film")
            ),
            "`Best Picture` is not a key",
        ),
    ];

    for (case, text, named_error) in cases {
        let output = import(case, "99.toml", &text);
        let error = String::from_utf8_lossy(&output.stderr);

        assert!(!output.status.success(), "{case}: {error}");
        assert!(error.contains(named_error), "{case}: {error}");
        assert!(output.stdout.is_empty(), "{case}");
    }
}

/// A season file is named for its ceremony, so a copy whose number was not changed cannot import over another season.
#[test]
fn a_file_named_for_another_ceremony_is_refused() {
    let text = format!(
        "{HEAD}{}{}{}",
        film("a", "A"),
        category("picture", "Best Picture", "film"),
        nominee("a", "a", "")
    );

    let output = import("named-for-another", "100.toml", &text);
    let error = String::from_utf8_lossy(&output.stderr);

    assert!(!output.status.success(), "{error}");
    assert!(error.contains("100.toml") && error.contains("ceremony 99"), "{error}");
}

/// A removal the import refuses ends the command non-zero, its report saying to force it, and writes nothing
/// (spec rule 4.1.6).
#[sqlx::test]
async fn rule_4_1_6_a_refused_removal_exits_non_zero(database: sqlx::PgPool) {
    let database_url = database.connect_options().to_url_lossy().to_string();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/98.toml");
    let the_98th = fs::read_to_string(&fixture).unwrap();
    let run = |file: PathBuf| {
        let database_url = database_url.clone();
        tokio::task::spawn_blocking(move || {
            Command::new(env!("CARGO_BIN_EXE_gold-ballot"))
                .args(["import".as_ref(), file.as_os_str(), "--apply".as_ref()])
                .env("DATABASE_URL", database_url)
                .output()
                .unwrap()
        })
    };
    assert!(run(fixture.clone()).await.unwrap().status.success());
    sqlx::query(
        "WITH player AS (
             INSERT INTO players (google_subject, email, created_at)
             VALUES ('pat', 'pat@example.com', TIMESTAMPTZ '2026-02-01 00:00:00+00') RETURNING id
         )
         INSERT INTO picks (player_id, category_id, kind, nominee_id)
         SELECT player.id, categories.id, 'will_win', nominees.id
         FROM player, categories JOIN nominees ON nominees.category_id = categories.id
         WHERE categories.key = 'actor-leading' AND nominees.key = 'ethan-hawke'",
    )
    .execute(&database)
    .await
    .unwrap();
    let hawke = "\n[[categories.nominees]]\nkey = \"ethan-hawke\"\nfilm = \"blue-moon\"\ncredited = \"Ethan Hawke\"\n";
    assert_eq!(the_98th.matches(hawke).count(), 1);
    let folder = std::env::temp_dir().join(format!("gold-ballot-import-{}-refused", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("98.toml"), the_98th.replace(hawke, "")).unwrap();

    let output = run(folder.join("98.toml")).await.unwrap();
    fs::remove_dir_all(&folder).unwrap();

    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(error.contains("refused"), "{error}");
    let report = String::from_utf8_lossy(&output.stdout);
    assert!(
        report.contains("Removing actor-leading/ethan-hawke deletes 1 pick.") && report.contains("--apply --force"),
        "{report}"
    );
    let picks: i64 = sqlx::query_scalar("SELECT count(*) FROM picks")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(picks, 1);
}

/// The production import may run a newer binary than the service, before the service has migrated the database:
/// it refuses, and writes nothing (P4.5's choices).
#[sqlx::test]
async fn an_import_refuses_a_database_without_every_migration_it_carries(database: sqlx::PgPool) {
    let database_url = database.connect_options().to_url_lossy().to_string();
    let newest: i64 = sqlx::query_scalar(
        "DELETE FROM _sqlx_migrations WHERE version = (SELECT max(version) FROM _sqlx_migrations) RETURNING version",
    )
    .fetch_one(&database)
    .await
    .unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/98.toml");

    let output = tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_gold-ballot"))
            .args(["import".as_ref(), fixture.as_os_str(), "--apply".as_ref()])
            .env("DATABASE_URL", database_url)
            .output()
            .unwrap()
    })
    .await
    .unwrap();

    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(
        error.contains(&newest.to_string()) && error.contains("deploy"),
        "{error}"
    );
    assert!(output.stdout.is_empty());
    let seasons: i64 = sqlx::query_scalar("SELECT count(*) FROM seasons")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(seasons, 0);
}

/// An import whose build is older than the database's schema refuses too: an apply approved after a deploy has migrated
/// the database would otherwise write with a binary that does not know the new schema (P4.5's choices).
#[sqlx::test]
async fn an_import_refuses_a_database_with_a_migration_it_lacks(database: sqlx::PgPool) {
    let database_url = database.connect_options().to_url_lossy().to_string();
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99991231000000, 'from a newer build', true, '\\x00', 0)",
    )
    .execute(&database)
    .await
    .unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/98.toml");

    let output = tokio::task::spawn_blocking(move || {
        Command::new(env!("CARGO_BIN_EXE_gold-ballot"))
            .args(["import".as_ref(), fixture.as_os_str(), "--apply".as_ref()])
            .env("DATABASE_URL", database_url)
            .output()
            .unwrap()
    })
    .await
    .unwrap();

    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(error.contains("99991231000000"), "{error}");
    let seasons: i64 = sqlx::query_scalar("SELECT count(*) FROM seasons")
        .fetch_one(&database)
        .await
        .unwrap();
    assert_eq!(seasons, 0);
}
