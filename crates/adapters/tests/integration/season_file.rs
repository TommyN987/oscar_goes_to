//! The season file (spec rule 4.1.1): the 99th as committed, the fixture of the 98th, and what a malformed file says.

use std::fs;
use std::path::{Path, PathBuf};

use adapters::season_file::{SeasonFileError, parse_season_file};
use domain::results::Results;
use domain::season::{Lead, Phase, Season, SeasonError};
use domain::time::{CalendarDate, UtcInstant};

/// The repository's `seasons/` folder (spec rule 2.1.1).
fn seasons_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../seasons")
}

fn parsed(path: &Path) -> Season {
    let text = fs::read_to_string(path).unwrap();
    parse_season_file(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn category_names(season: &Season) -> Vec<&str> {
    season
        .categories()
        .iter()
        .map(|category| category.name.as_str())
        .collect()
}

/// The 24 categories, in ballot order, named as the Academy names them.
const CATEGORY_NAMES: [&str; 24] = [
    "Best Picture",
    "Directing",
    "Actor in a Leading Role",
    "Actress in a Leading Role",
    "Actor in a Supporting Role",
    "Actress in a Supporting Role",
    "Writing (Original Screenplay)",
    "Writing (Adapted Screenplay)",
    "Casting",
    "Cinematography",
    "Costume Design",
    "Film Editing",
    "Makeup and Hairstyling",
    "Production Design",
    "Music (Original Score)",
    "Music (Original Song)",
    "Sound",
    "Visual Effects",
    "Animated Feature Film",
    "International Feature Film",
    "Documentary Feature Film",
    "Animated Short Film",
    "Live Action Short Film",
    "Documentary Short Film",
];

/// The categories that lead with who is credited; the rest lead with the film.
const LED_BY_THE_CREDIT: [&str; 5] = [
    "Directing",
    "Actor in a Leading Role",
    "Actress in a Leading Role",
    "Actor in a Supporting Role",
    "Actress in a Supporting Role",
];

fn assert_leads(season: &Season) {
    for category in season.categories() {
        let expected = if LED_BY_THE_CREDIT.contains(&category.name.as_str()) {
            Lead::Credited
        } else {
            Lead::Film
        };
        assert_eq!(category.lead, expected, "{}", category.name);
    }
}

/// 2027-03-14 19:00 EDT, the ceremony's published start: 23:00 UTC.
const LOCK_OF_THE_99TH: UtcInstant = UtcInstant::from_millis_since_epoch(1_805_065_200_000);
/// 2027-01-21, when the 99th's nominations are announced: 20,839 days after 1970-01-01.
const NOMINATIONS_OF_THE_99TH: CalendarDate = CalendarDate::from_days_since_epoch(20_839);

/// Rules 1.1.1 and 4.1.1: the committed file of the 99th loads, with its 24 categories in order and no nominees yet.
/// Its phase is Upcoming whatever the time: rule 4.1.7's half that needs no import, which P4.3 closes.
#[test]
fn rule_1_1_1_the_99th_seed_loads_with_24_categories() {
    let the_99th = parsed(&seasons_folder().join("99.toml"));

    assert_eq!(the_99th.ceremony_number(), 99);
    assert_eq!(the_99th.lock_instant(), LOCK_OF_THE_99TH);
    // Rule 4.1.11: the file carries the nominations date for display.
    assert_eq!(the_99th.nominations_on(), Some(NOMINATIONS_OF_THE_99TH));
    assert_eq!(category_names(&the_99th), CATEGORY_NAMES);
    assert_leads(&the_99th);
    assert!(the_99th.films().is_empty());
    assert!(!the_99th.has_nominees());
    assert_eq!(
        the_99th.phase(LOCK_OF_THE_99TH.earlier_by_millis(1), &Results::default()),
        Phase::Upcoming
    );
}

/// Every file in `seasons/` parses, so a seed's pull request fails in CI before it reaches the import.
/// The folder holds season files only, each named for its ceremony: a copied file still carrying the old number
/// would otherwise import over that season.
#[test]
fn rule_4_1_1_every_season_file_parses() {
    let mut files = 0;
    for entry in fs::read_dir(seasons_folder()).unwrap() {
        let path = entry.unwrap().path();
        assert_eq!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("toml"),
            "{}",
            path.display()
        );
        let season = parsed(&path);
        assert_eq!(
            path.file_stem().and_then(|stem| stem.to_str()),
            Some(season.ceremony_number().to_string().as_str()),
            "{}",
            path.display()
        );
        files += 1;
    }
    assert!(files > 0);
}

/// A file that is not a season, as TOML or in its shape, fails naming the line (spec rule 4.1.1).
/// A field missing from a table is placed at the table's first line: the file's first line for a top-level field.
#[test]
fn rule_4_1_1_a_malformed_file_fails_naming_the_line() {
    let head = "ceremony = 99\nlock = 2027-03-14T19:00:00-04:00\n";
    let category = "\n[[categories]]\nkey = \"best-picture\"\nname = \"Best Picture\"\nleads_with = \"film\"\n";
    let cases = [
        ("a syntax error", format!("ceremony = 99\nlock = \n{category}"), 2),
        (
            "a lock without an offset",
            format!("ceremony = 99\nlock = 2027-03-14T19:00:00\n{category}"),
            2,
        ),
        (
            "a missing name",
            format!("{head}\n[[categories]]\nkey = \"best-picture\"\nleads_with = \"film\"\n"),
            4,
        ),
        ("an unknown field", format!("{head}{category}crdited = \"x\"\n"), 8),
        (
            "an unknown lead",
            format!("{head}\n[[categories]]\nkey = \"best-picture\"\nname = \"Best Picture\"\nleads_with = \"song\"\n"),
            7,
        ),
        (
            "a key that is not one",
            format!("{head}\n[[categories]]\nkey = \"Best Picture\"\nname = \"Best Picture\"\nleads_with = \"film\"\n"),
            5,
        ),
        ("a missing lock", format!("# The 99th\nceremony = 99\n{category}"), 1),
        (
            "a nominations date with a time",
            format!("{head}nominations_on = 2027-01-21T05:30:00-08:00\n{category}"),
            3,
        ),
        (
            "a nominations date with a local time",
            format!("{head}nominations_on = 2027-01-21T05:30:00\n{category}"),
            3,
        ),
        (
            "a nominations date that does not exist",
            format!("{head}nominations_on = 2027-02-30\n{category}"),
            3,
        ),
        (
            "a film without a title",
            format!("{head}\n[[films]]\nkey = \"sinners\"\n{category}"),
            4,
        ),
        (
            "a nominee's misspelled field",
            format!(
                "{head}{category}\n[[categories.nominees]]\nkey = \"sinners\"\nfilm = \"sinners\"\ncredit = \"x\"\n"
            ),
            12,
        ),
    ];

    for (case, text, line) in cases {
        let error = parse_season_file(&text).expect_err(case);
        let SeasonFileError::Malformed { line: named, .. } = &error else {
            panic!("{case}: expected a malformed file, got {error}");
        };
        assert_eq!(*named, Some(line), "{case}: {error}");
        assert!(
            error.to_string().starts_with(&format!("line {line}: ")),
            "{case}: {error}"
        );
    }
}

/// A well-formed file that breaks rule 4.1.4 comes back with the domain's named error, which names the key.
/// The rest of rule 4.1.4, the import exiting non-zero, is P4.3's.
#[test]
fn a_file_breaking_rule_4_1_4_fails_with_its_named_error() {
    let text = "ceremony = 99\nlock = 2027-03-14T19:00:00-04:00\n
[[categories]]\nkey = \"best-picture\"\nname = \"Best Picture\"\nleads_with = \"film\"\n
[[categories.nominees]]\nkey = \"sinners\"\nfilm = \"sinners\"\n";

    let error = parse_season_file(text).unwrap_err();

    assert!(
        matches!(error, SeasonFileError::Invalid(SeasonError::UnknownFilm { .. })),
        "{error}"
    );
    assert!(error.to_string().contains("`sinners`"), "{error}");
}

/// The fixture: the real 98th, with every nominee, as the Academy announced them. Its pages show real ballots.
fn the_98th() -> Season {
    parsed(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/98.toml"))
}

/// 2026-03-15 19:00 EDT, when the 98th began: 23:00 UTC.
const LOCK_OF_THE_98TH: UtcInstant = UtcInstant::from_millis_since_epoch(1_773_615_600_000);

#[test]
fn the_98th_has_every_nominee_and_is_open_before_its_lock() {
    let the_98th = the_98th();
    let nominees = |name: &str| {
        the_98th
            .categories()
            .iter()
            .find(|category| category.name == name)
            .map_or(0, |category| category.nominees.len())
    };

    assert_eq!(the_98th.ceremony_number(), 98);
    assert_eq!(the_98th.lock_instant(), LOCK_OF_THE_98TH);
    assert_eq!(category_names(&the_98th), CATEGORY_NAMES);
    assert_leads(&the_98th);
    assert_eq!(nominees("Best Picture"), 10);
    for name in CATEGORY_NAMES.iter().filter(|name| **name != "Best Picture") {
        assert_eq!(nominees(name), 5, "{name}");
    }
    assert_eq!(
        the_98th.phase(LOCK_OF_THE_98TH.earlier_by_millis(1), &Results::default()),
        Phase::Open
    );
}

/// One nominee of each kind rule 4.1.12 names: acting, craft, international and song.
#[test]
fn the_98th_holds_a_credit_and_a_title_where_a_row_shows_them() {
    let the_98th = the_98th();
    let nominee = |category: &str, key: &str| {
        let category = the_98th
            .categories()
            .iter()
            .find(|found| found.key.as_str() == category)
            .unwrap();
        let nominee = category
            .nominees
            .iter()
            .find(|found| found.key.as_str() == key)
            .unwrap()
            .clone();
        let film = the_98th.film_of(&nominee).title.clone();
        (film, nominee.credited, nominee.title)
    };

    assert_eq!(
        nominee("actor-leading", "michael-b-jordan"),
        ("Sinners".into(), Some("Michael B. Jordan".into()), None)
    );
    assert_eq!(nominee("sound", "f1"), ("F1".into(), None, None));
    assert_eq!(
        nominee("international-feature", "sentimental-value"),
        ("Sentimental Value".into(), Some("Norway".into()), None)
    );
    assert_eq!(
        nominee("original-song", "golden"),
        (
            "KPop Demon Hunters".into(),
            Some(
                "Ejae, Mark Sonnenblick, Joong Gyu Kwak, Yu Han Lee, Hee Dong Nam, Jeong Hoon Seo and Teddy Park"
                    .into()
            ),
            Some("Golden".into())
        )
    );
}
