//! The current season, which anyone may read (spec rules 1.1.4, 4.1.12 and 4.6.2).

use application::season::{self, CurrentSeason};
use axum::Json;
use axum::extract::State;
use domain::season::{Lead, Nominee, Phase};
use serde::Serialize;
use utoipa::ToSchema;

use super::ApiState;
use super::error::ApiError;
use super::instant::{iso_date, rfc_3339};

/// The current season: its categories and nominees, where it stands, and when picks lock.
#[derive(Serialize, ToSchema)]
pub struct Season {
    /// The ceremony's number: 99 for the 99th Academy Awards.
    ceremony: u32,
    /// When picks lock, at the ceremony's start, in RFC 3339, UTC.
    #[schema(format = DateTime)]
    lock_at: String,
    /// The day the nominations are announced, as the Academy gives it, in ISO 8601; null until the season file
    /// carries it (spec rule 4.1.11).
    #[schema(format = Date, required = true)]
    nominations_on: Option<String>,
    phase: SeasonPhase,
    /// In the season's order.
    categories: Vec<SeasonCategory>,
    /// The server's clock when it read the season, in RFC 3339, UTC: a page counts down to the lock from it,
    /// not from the viewer's clock (spec rule 4.2.8).
    #[schema(format = DateTime)]
    server_time: String,
}

/// Where the season stands, derived from the clock and the results (spec rule 1.1.5).
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SeasonPhase {
    /// The nominees are not announced yet.
    Upcoming,
    /// Players may pick.
    Open,
    /// Picks are locked, and a category awaits its result.
    Locked,
    /// Every category has a result.
    Complete,
}

#[derive(Serialize, ToSchema)]
pub struct SeasonCategory {
    key: String,
    name: String,
    /// In the season's order; empty while the season is upcoming.
    nominees: Vec<SeasonNominee>,
}

/// A nominee as a row shows it, in two lines (spec rule 4.1.12).
#[derive(Serialize, ToSchema)]
pub struct SeasonNominee {
    key: String,
    /// The nominee's own title, such as a song's; otherwise the film or who is credited, as its category leads.
    headline: String,
    /// The rest, the film first, joined by " · "; null when nothing is left.
    #[schema(required = true)]
    detail: Option<String>,
}

impl TryFrom<CurrentSeason> for Season {
    type Error = ApiError;

    fn try_from(current: CurrentSeason) -> Result<Self, ApiError> {
        let season = &current.season;
        let categories = season
            .categories()
            .iter()
            .map(|category| SeasonCategory {
                key: category.key.as_str().to_owned(),
                name: category.name.clone(),
                nominees: category
                    .nominees
                    .iter()
                    .map(|nominee| {
                        let (headline, detail) = lines(category.lead, &season.film_of(nominee).title, nominee);
                        SeasonNominee {
                            key: nominee.key.as_str().to_owned(),
                            headline,
                            detail,
                        }
                    })
                    .collect(),
            })
            .collect();
        Ok(Self {
            ceremony: season.ceremony_number(),
            lock_at: rfc_3339(season.lock_instant())?,
            nominations_on: season.nominations_on().map(iso_date).transpose()?,
            phase: match current.phase {
                Phase::Upcoming => SeasonPhase::Upcoming,
                Phase::Open => SeasonPhase::Open,
                Phase::Locked => SeasonPhase::Locked,
                Phase::Complete => SeasonPhase::Complete,
            },
            categories,
            server_time: rfc_3339(current.read_at)?,
        })
    }
}

/// A nominee's headline and second line (spec rule 4.1.12). The headline is its own title if it has one,
/// otherwise the film or the credit, as its category leads; the second line holds the rest, the film first.
fn lines(lead: Lead, film: &str, nominee: &Nominee) -> (String, Option<String>) {
    let credited = nominee.credited.as_deref();
    let (headline, rest) = match (nominee.title.as_deref(), lead, credited) {
        (Some(title), _, _) => (title, [Some(film), credited]),
        (None, Lead::Credited, Some(credit)) => (credit, [Some(film), None]),
        (None, _, _) => (film, [None, credited]),
    };
    let rest: Vec<&str> = rest.into_iter().flatten().collect();
    (headline.to_owned(), (!rest.is_empty()).then(|| rest.join(" · ")))
}

/// Get the current season
///
/// The season with the highest ceremony number, with its categories, nominees, phase and lock instant; public,
/// since the signed-out page shows its number and date (spec rules 1.1.4, 4.6.2 and 4.8.1.1).
#[utoipa::path(
    get,
    path = "/season",
    operation_id = "get_current_season",
    tag = "season",
    responses(
        (status = OK, description = "The current season.", body = Season),
        (status = NOT_FOUND, description = "No season is stored yet (`no_season`).", body = ApiError),
        (status = INTERNAL_SERVER_ERROR, description = "The server failed.", body = ApiError),
    )
)]
pub async fn get_current_season(State(state): State<ApiState>) -> Result<Json<Season>, ApiError> {
    let current = season::current_season(&state.storage, state.clock.as_ref())
        .await?
        .ok_or_else(ApiError::no_season)?;
    Ok(Json(Season::try_from(current)?))
}
