//! Calendar dates between the domain's day count and the `time` crate's dates (spec rule 4.1.11).

use domain::time::CalendarDate;
use time::Date;

/// The Julian day number of 1970-01-01, the domain's day zero.
const JULIAN_DAY_OF_THE_EPOCH: i32 = 2_440_588;

/// The domain's day for `date`.
pub fn calendar_date(date: Date) -> CalendarDate {
    CalendarDate::from_days_since_epoch(date.to_julian_day() - JULIAN_DAY_OF_THE_EPOCH)
}

/// The date `day` names; `None` for a day outside what `time` holds, about ten thousand years either way.
pub fn date(day: CalendarDate) -> Option<Date> {
    let julian_day = day.days_since_epoch().checked_add(JULIAN_DAY_OF_THE_EPOCH)?;
    Date::from_julian_day(julian_day).ok()
}

#[cfg(test)]
mod tests {
    use time::Month;

    use super::*;

    #[test]
    fn a_date_goes_to_its_day_count_and_back() {
        for (year, month, day, days_since_epoch) in [(1970, Month::January, 1, 0), (2027, Month::January, 21, 20_839)] {
            let as_date = Date::from_calendar_date(year, month, day).unwrap();
            let as_day = calendar_date(as_date);

            assert_eq!(as_day.days_since_epoch(), days_since_epoch);
            assert_eq!(date(as_day), Some(as_date));
        }
    }

    #[test]
    fn a_day_outside_what_time_holds_is_none() {
        assert_eq!(date(CalendarDate::from_days_since_epoch(i32::MAX)), None);
    }
}
