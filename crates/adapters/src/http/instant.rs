//! Instants and dates on the wire.

use domain::time::{CalendarDate, UtcInstant};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::error::ApiError;
use crate::calendar_date::date;

/// An instant the store gave back, written as RFC 3339; one outside what RFC 3339 can write is the server's fault.
pub fn rfc_3339(instant: UtcInstant) -> Result<String, ApiError> {
    let nanos = i128::from(instant.millis_since_epoch()) * 1_000_000;
    let formatted = OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .ok()
        .and_then(|instant| instant.format(&Rfc3339).ok());
    formatted.ok_or_else(|| {
        tracing::error!("a stored instant cannot be written as RFC 3339");
        ApiError::internal()
    })
}

/// A day the store gave back, written as an ISO 8601 date, such as `2027-01-21`; one outside the calendar is the
/// server's fault.
pub fn iso_date(day: CalendarDate) -> Result<String, ApiError> {
    date(day).map(|date| date.to_string()).ok_or_else(|| {
        tracing::error!("a stored date is outside the calendar");
        ApiError::internal()
    })
}
