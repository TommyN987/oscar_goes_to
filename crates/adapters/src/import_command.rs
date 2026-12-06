//! `gold-ballot import`: reads a season file and imports it (spec rules 4.1.3 to 4.1.6).
//! It has no route: only the binary's command line reaches it (spec rule 3.3.5).

use std::path::{Path, PathBuf};

use application::season_import::{ImportMode, ImportReport};
use domain::season::Season;
use domain::seed_diff::Changes;
use domain::time::{CalendarDate, UtcInstant};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::calendar_date::date;
use crate::season_file::{SeasonFileError, parse_season_file};

pub const USAGE: &str = "usage: gold-ballot import <season file> [--apply [--force]]";

/// What the command line asks of an import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportCommand {
    pub file: PathBuf,
    pub mode: ImportMode,
}

/// Why an import stopped before it reached the database.
#[derive(Debug, thiserror::Error)]
pub enum ImportCommandError {
    #[error("{0}\n{USAGE}")]
    Usage(String),
    #[error("cannot read {file}: {source}")]
    Read { file: String, source: std::io::Error },
    /// The file is not a valid season (spec rule 4.1.4).
    #[error("{file}: {source}")]
    Season { file: String, source: SeasonFileError },
    /// A season file is named for its ceremony, so a copy still carrying another number imports over nothing.
    #[error("{file} holds ceremony {ceremony}; a season file is named for its ceremony, as {ceremony}.toml")]
    NamedForAnotherCeremony { file: String, ceremony: u32 },
}

impl ImportCommand {
    /// Reads the arguments after `import`. Without `--apply` the import is a dry run.
    pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Self, ImportCommandError> {
        let (mut apply, mut force, mut files) = (false, false, Vec::new());
        for argument in arguments {
            match argument.as_str() {
                "--apply" => apply = true,
                "--force" => force = true,
                flag if flag.starts_with("--") => {
                    return Err(ImportCommandError::Usage(format!("unknown flag `{flag}`")));
                }
                _ => files.push(PathBuf::from(argument)),
            }
        }
        let mode = match (apply, force) {
            (false, false) => ImportMode::DryRun,
            (true, false) => ImportMode::Apply,
            (true, true) => ImportMode::ForcedApply,
            (false, true) => return Err(ImportCommandError::Usage("--force needs --apply".into())),
        };
        match <[PathBuf; 1]>::try_from(files) {
            Ok([file]) => Ok(Self { file, mode }),
            Err(_) => Err(ImportCommandError::Usage("name exactly one season file".into())),
        }
    }
}

/// Reads the season in `file`, which must be named for its ceremony.
pub fn read_season(file: &Path) -> Result<Season, ImportCommandError> {
    let shown = file.display().to_string();
    let text = std::fs::read_to_string(file).map_err(|source| ImportCommandError::Read {
        file: shown.clone(),
        source,
    })?;
    let season = parse_season_file(&text).map_err(|source| ImportCommandError::Season {
        file: shown.clone(),
        source,
    })?;
    let ceremony = season.ceremony_number();
    if file.file_stem().and_then(|stem| stem.to_str()) != Some(ceremony.to_string().as_str()) {
        return Err(ImportCommandError::NamedForAnotherCeremony { file: shown, ceremony });
    }
    Ok(season)
}

/// The report an import prints: what it adds, changes and removes, what its removals delete, and what it wrote
/// (spec rule 4.1.5).
pub fn report_text(incoming: &Season, report: &ImportReport, mode: ImportMode) -> String {
    let mut text = String::new();
    let ceremony = incoming.ceremony_number();
    let mut line = |line: String| {
        text.push_str(&line);
        text.push('\n');
    };
    match &report.stored {
        None => line(match incoming.nominations_on() {
            None => format!(
                "Season {ceremony} is new. It locks at {}.",
                shown_instant(incoming.lock_instant())
            ),
            Some(day) => format!(
                "Season {ceremony} is new. It locks at {}. Its nominations are announced on {}.",
                shown_instant(incoming.lock_instant()),
                shown_date(Some(day))
            ),
        }),
        Some(_) => line(format!("Season {ceremony} is already stored.")),
    }
    if let Some((stored, incoming)) = report.diff.lock_instant {
        line(format!(
            "The lock moves from {} to {}.",
            shown_instant(stored),
            shown_instant(incoming)
        ));
    }
    if let Some((stored, incoming)) = report.diff.nominations_on {
        line(format!(
            "The nominations date changes from {} to {}.",
            shown_date(stored),
            shown_date(incoming)
        ));
    }
    changes(&mut line, "Films", &report.diff.films, |key| key.as_str().to_owned());
    changes(&mut line, "Categories", &report.diff.categories, |key| {
        key.as_str().to_owned()
    });
    changes(&mut line, "Nominees", &report.diff.nominees, |(category, nominee)| {
        format!("{category}/{nominee}")
    });
    if report.diff.is_empty() {
        line("Nothing changes.".into());
    }
    for ((category, nominee), used) in &report.deletions.nominees {
        let mut deleted = Vec::new();
        if used.picks > 0 {
            deleted.push(counted(used.picks, "pick", "picks"));
        }
        if used.wins > 0 {
            deleted.push(format!(
                "its win in {}",
                counted(used.wins, "result entry", "result entries")
            ));
        }
        line(format!(
            "Removing {category}/{nominee} deletes {}.",
            deleted.join(" and ")
        ));
    }
    for (category, entries) in &report.deletions.categories {
        line(format!(
            "Removing category {category} deletes {}.",
            counted(*entries, "result entry", "result entries")
        ));
    }
    let deletes = !report.deletions.is_empty();
    line(match (report.written, mode) {
        (true, _) => "Written.".into(),
        (false, _) if report.diff.is_empty() => "Nothing to write.".into(),
        (false, ImportMode::DryRun) if deletes => {
            "Dry run: nothing was written. Run again with --apply --force to write it and delete what the removals delete."
                .into()
        }
        (false, ImportMode::DryRun) => "Dry run: nothing was written. Run again with --apply to write it.".into(),
        (false, _) => "Nothing was written: the removals above delete picks or results. \
             Run again with --apply --force to delete them."
            .into(),
    });
    text
}

fn changes<Key>(line: &mut impl FnMut(String), kind: &str, changes: &Changes<Key>, shown: impl Fn(&Key) -> String) {
    for (what, keys) in [
        ("added", &changes.added),
        ("changed", &changes.changed),
        ("removed", &changes.removed),
    ] {
        if !keys.is_empty() {
            let listed: Vec<String> = keys.iter().map(&shown).collect();
            line(format!("{kind} {what} ({}): {}", keys.len(), listed.join(", ")));
        }
    }
    if changes.reordered {
        line(format!("{kind} reordered."));
    }
}

fn counted(count: u64, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// A nominations date as the file writes it, such as `2027-01-21`, or "none".
fn shown_date(day: Option<CalendarDate>) -> String {
    match day {
        None => "none".to_owned(),
        Some(day) => date(day).map_or_else(
            || format!("{} days after 1970", day.days_since_epoch()),
            |date| date.to_string(),
        ),
    }
}

/// An instant as RFC 3339 in UTC, such as `2027-03-14T23:00:00Z`.
fn shown_instant(instant: UtcInstant) -> String {
    let nanos = i128::from(instant.millis_since_epoch()) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|instant| instant.format(&Rfc3339).ok())
        .unwrap_or_else(|| format!("{} ms after 1970", instant.millis_since_epoch()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(arguments: &[&str]) -> Result<ImportCommand, ImportCommandError> {
        ImportCommand::parse(arguments.iter().map(|argument| (*argument).to_owned()))
    }

    fn command(mode: ImportMode) -> ImportCommand {
        ImportCommand {
            file: PathBuf::from("seasons/99.toml"),
            mode,
        }
    }

    #[test]
    fn rule_4_1_5_an_import_is_a_dry_run_unless_it_says_apply() {
        assert_eq!(parsed(&["seasons/99.toml"]).unwrap(), command(ImportMode::DryRun));
        assert_eq!(
            parsed(&["seasons/99.toml", "--apply"]).unwrap(),
            command(ImportMode::Apply)
        );
        assert_eq!(
            parsed(&["seasons/99.toml", "--apply", "--force"]).unwrap(),
            command(ImportMode::ForcedApply)
        );
        assert_eq!(
            parsed(&["--force", "--apply", "seasons/99.toml"]).unwrap(),
            command(ImportMode::ForcedApply)
        );
    }

    #[test]
    fn anything_but_one_file_and_known_flags_is_refused_with_the_usage() {
        for arguments in [
            &[][..],
            &["seasons/99.toml", "seasons/98.toml"],
            &["seasons/99.toml", "--dry-run"],
            &["seasons/99.toml", "--force"],
            &["--apply"],
        ] {
            let error = parsed(arguments).unwrap_err();
            assert!(matches!(error, ImportCommandError::Usage(_)), "{arguments:?}");
            assert!(error.to_string().ends_with(USAGE), "{arguments:?}");
        }
    }
}
