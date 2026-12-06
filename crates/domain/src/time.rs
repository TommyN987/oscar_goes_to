//! Time as the rules need it: instants that can be compared, and calendar dates that are only shown.

/// A point in time, in whole milliseconds since the Unix epoch, UTC.
///
/// The rules only compare instants, so this crate needs no calendar and no time library.
/// Adapters convert to and from their own time types at the edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcInstant {
    millis_since_epoch: i64,
}

impl UtcInstant {
    pub const fn from_millis_since_epoch(millis_since_epoch: i64) -> Self {
        Self { millis_since_epoch }
    }

    pub const fn millis_since_epoch(self) -> i64 {
        self.millis_since_epoch
    }

    /// The instant `millis` milliseconds before this one.
    pub const fn earlier_by_millis(self, millis: i64) -> Self {
        Self::from_millis_since_epoch(self.millis_since_epoch.saturating_sub(millis))
    }
}

/// A calendar date, as days since 1970-01-01: a day as announced, belonging to no time zone, such as the day the
/// nominations are announced (spec rule 4.1.11).
///
/// The rules only compare it with another, so this crate needs no calendar; adapters convert at the edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CalendarDate {
    days_since_epoch: i32,
}

impl CalendarDate {
    pub const fn from_days_since_epoch(days_since_epoch: i32) -> Self {
        Self { days_since_epoch }
    }

    pub const fn days_since_epoch(self) -> i32 {
        self.days_since_epoch
    }
}
