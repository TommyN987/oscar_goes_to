//! Sessions: how long one lasts.

use crate::time::UtcInstant;

/// A session ends this long after its last use (spec rule 3.2.4).
pub const LIFETIME_MILLIS: i64 = 90 * 24 * 60 * 60 * 1000;

/// The instant a session must have been last used after, to be live at `now`.
///
/// A session used exactly at this instant has ended. Storage compares against it,
/// so the 90 days are stated once, here.
pub fn live_if_used_after(now: UtcInstant) -> UtcInstant {
    now.earlier_by_millis(LIFETIME_MILLIS)
}

/// The instant a session's recorded use must be before, to be recorded again at `now`.
///
/// A request writes its use only once the recorded one is an hour old, so most requests write nothing
/// (review of P3.2, finding 6.5). A session then ends up to an hour before 90 days after its last request.
pub fn record_use_if_used_before(now: UtcInstant) -> UtcInstant {
    now.earlier_by_millis(LAST_USE_PRECISION_MILLIS)
}

/// How stale a session's recorded use may grow.
const LAST_USE_PRECISION_MILLIS: i64 = 60 * 60 * 1000;

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MILLIS: i64 = 24 * 60 * 60 * 1000;

    #[test]
    fn rule_3_2_4_a_session_must_have_been_used_in_the_last_90_days() {
        let day_1090 = UtcInstant::from_millis_since_epoch(1090 * DAY_MILLIS);
        let day_1000 = UtcInstant::from_millis_since_epoch(1000 * DAY_MILLIS);

        assert_eq!(live_if_used_after(day_1090), day_1000);
    }

    /// Review of P3.2, finding 6.5: a request within the hour of the recorded use writes nothing.
    #[test]
    fn a_use_is_recorded_again_once_the_recorded_one_is_an_hour_old() {
        let noon = UtcInstant::from_millis_since_epoch(1000 * DAY_MILLIS + 12 * 60 * 60 * 1000);
        let eleven = UtcInstant::from_millis_since_epoch(1000 * DAY_MILLIS + 11 * 60 * 60 * 1000);

        assert_eq!(record_use_if_used_before(noon), eleven);
    }
}
