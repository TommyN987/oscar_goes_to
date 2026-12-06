//! The season file (spec rule 4.1.1): one TOML file per ceremony in `seasons/`, read into the domain's `Season`.
//!
//! A file that is not TOML, or not shaped as a season, fails naming its line. A well-shaped file that breaks
//! rule 4.1.4 fails with the domain's error, which names the key at fault.

use domain::key::InvalidKey;
use domain::season::{Category, CategoryKey, Film, FilmKey, Lead, Nominee, NomineeKey, Season, SeasonError};
use domain::time::{CalendarDate, UtcInstant};
use serde::{Deserialize, Deserializer};
use toml::value::{Datetime, Offset};

use crate::calendar_date::calendar_date;

/// Why a season file could not be read as a season.
#[derive(Debug, thiserror::Error)]
pub enum SeasonFileError {
    /// The text is not TOML, or not shaped as a season: a field missing, unknown or of the wrong kind.
    /// `line` counts from 1; it is `None` only when the parser could not place the fault.
    #[error("{}", located(*.line, .message))]
    Malformed { line: Option<usize>, message: String },
    /// The file is shaped as a season, and breaks one of rule 4.1.4's checks.
    #[error(transparent)]
    Invalid(#[from] SeasonError),
}

fn located(line: Option<usize>, message: &str) -> String {
    line.map_or_else(|| message.to_owned(), |line| format!("line {line}: {message}"))
}

/// Reads a season file's text as a season.
///
/// Pre: none; any text is accepted. Post: `Ok` holds a season that meets every check of `Season::new`.
pub fn parse_season_file(text: &str) -> Result<Season, SeasonFileError> {
    let file: SeasonFile = toml::from_str(text).map_err(|error| SeasonFileError::Malformed {
        line: error.span().map(|span| line_of(text, span.start)),
        message: error.message().to_owned(),
    })?;
    let films = file
        .films
        .into_iter()
        .map(|film| Film {
            key: film.key,
            title: film.title,
        })
        .collect();
    let categories = file
        .categories
        .into_iter()
        .map(|category| Category {
            key: category.key,
            name: category.name,
            lead: match category.leads_with {
                LeadsWith::Film => Lead::Film,
                LeadsWith::Credited => Lead::Credited,
            },
            nominees: category
                .nominees
                .into_iter()
                .map(|nominee| Nominee {
                    key: nominee.key,
                    film: nominee.film,
                    credited: nominee.credited,
                    title: nominee.title,
                })
                .collect(),
        })
        .collect();
    Ok(Season::new(file.ceremony, file.lock, films, categories)?.with_nominations_on(file.nominations_on))
}

/// The line, counting from 1, that holds the byte at `offset`.
fn line_of(text: &str, offset: usize) -> usize {
    text.bytes().take(offset).filter(|byte| *byte == b'\n').count() + 1
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SeasonFile {
    ceremony: u32,
    /// When picks lock: the ceremony's published start, with its offset from UTC (spec rule 1.1.4).
    #[serde(deserialize_with = "instant")]
    lock: UtcInstant,
    /// The day the nominations are announced, for display (spec rule 4.1.11).
    #[serde(default, deserialize_with = "nominations_date")]
    nominations_on: Option<CalendarDate>,
    /// Absent until the nominations are announced (spec rule 4.1.7).
    #[serde(default)]
    films: Vec<FilmEntry>,
    #[serde(default)]
    categories: Vec<CategoryEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FilmEntry {
    #[serde(deserialize_with = "film_key")]
    key: FilmKey,
    title: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CategoryEntry {
    #[serde(deserialize_with = "category_key")]
    key: CategoryKey,
    name: String,
    leads_with: LeadsWith,
    #[serde(default)]
    nominees: Vec<NomineeEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum LeadsWith {
    Film,
    Credited,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NomineeEntry {
    #[serde(deserialize_with = "nominee_key")]
    key: NomineeKey,
    #[serde(deserialize_with = "film_key")]
    film: FilmKey,
    credited: Option<String>,
    title: Option<String>,
}

fn film_key<'de, D: Deserializer<'de>>(deserializer: D) -> Result<FilmKey, D::Error> {
    key(deserializer, FilmKey::parse)
}

fn category_key<'de, D: Deserializer<'de>>(deserializer: D) -> Result<CategoryKey, D::Error> {
    key(deserializer, CategoryKey::parse)
}

fn nominee_key<'de, D: Deserializer<'de>>(deserializer: D) -> Result<NomineeKey, D::Error> {
    key(deserializer, NomineeKey::parse)
}

fn key<'de, D: Deserializer<'de>, K>(deserializer: D, parse: fn(&str) -> Result<K, InvalidKey>) -> Result<K, D::Error> {
    parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}

/// A date alone, such as `2027-01-21`: a day as the Academy announces it, in no time zone, so a time is refused.
fn nominations_date<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<CalendarDate>, D::Error> {
    use serde::de::Error;

    let datetime = Datetime::deserialize(deserializer)?;
    let (Some(date), None, None) = (datetime.date, datetime.time, datetime.offset) else {
        return Err(D::Error::custom(
            "the nominations date is a date alone, such as 2027-01-21",
        ));
    };
    let day = time::Month::try_from(date.month)
        .and_then(|month| time::Date::from_calendar_date(i32::from(date.year), month, date.day))
        .map_err(D::Error::custom)?;
    Ok(Some(calendar_date(day)))
}

/// An offset date-time, such as `2027-03-14T19:00:00-04:00`. One without an offset names no instant, so it is refused.
fn instant<'de, D: Deserializer<'de>>(deserializer: D) -> Result<UtcInstant, D::Error> {
    use serde::de::Error;

    let datetime = Datetime::deserialize(deserializer)?;
    let (Some(date), Some(time), Some(offset)) = (datetime.date, datetime.time, datetime.offset) else {
        return Err(D::Error::custom(
            "the lock needs a date, a time and an offset from UTC, such as 2027-03-14T19:00:00-04:00",
        ));
    };
    let offset_seconds = match offset {
        Offset::Z => 0,
        Offset::Custom { minutes } => i32::from(minutes) * 60,
    };
    let instant = time::Month::try_from(date.month)
        .and_then(|month| time::Date::from_calendar_date(i32::from(date.year), month, date.day))
        .and_then(|day| {
            let at = time::Time::from_hms_nano(
                time.hour,
                time.minute,
                time.second.unwrap_or(0),
                time.nanosecond.unwrap_or(0),
            )?;
            Ok(day
                .with_time(at)
                .assume_offset(time::UtcOffset::from_whole_seconds(offset_seconds)?))
        })
        .map_err(D::Error::custom)?;
    let millis = i64::try_from(instant.unix_timestamp_nanos() / 1_000_000).map_err(D::Error::custom)?;
    Ok(UtcInstant::from_millis_since_epoch(millis))
}
