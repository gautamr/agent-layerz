//! Calendar days in UTC, worked out from seconds since the Unix epoch. The pure core takes the
//! time as a number and reads no clock (decision-23); the binary gives it the seconds.

use std::fmt;

/// A real day of the Gregorian calendar between 0001-01-01 and 9999-12-31, in UTC: the day a run of
/// `alz spec archive` starts on, which names the archive folder (spec §9.6 "Archive").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UtcDay {
    year: u16,
    month: u8,
    day: u8,
}

impl UtcDay {
    /// The UTC day that holds the second `seconds` after 1970-01-01T00:00:00Z, or none for a day
    /// after 9999-12-31.
    #[must_use]
    pub fn from_unix_seconds(seconds: u64) -> Option<Self> {
        let days = i64::try_from(seconds / 86_400).ok()?;
        let (year, month, day) = civil_from_days(days);
        Some(Self {
            year: u16::try_from(year)
                .ok()
                .filter(|year| (1..=9999).contains(year))?,
            month: u8::try_from(month).ok()?,
            day: u8::try_from(day).ok()?,
        })
    }
}

impl fmt::Display for UtcDay {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02}",
            self.year, self.month, self.day
        )
    }
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm), as
/// year, month and day.
pub(crate) fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::UtcDay;

    fn shown(seconds: u64) -> Option<String> {
        UtcDay::from_unix_seconds(seconds).map(|day| day.to_string())
    }

    /// Spec §9.6 "Archive": the date of the archive folder is the UTC day of the run.
    #[test]
    fn a_day_is_the_utc_day_of_the_second_and_a_leap_day_is_real() {
        assert_eq!(shown(0).as_deref(), Some("1970-01-01"));
        assert_eq!(shown(86_399).as_deref(), Some("1970-01-01"));
        assert_eq!(shown(86_400).as_deref(), Some("1970-01-02"));
        assert_eq!(shown(951_782_400).as_deref(), Some("2000-02-29"));
        assert_eq!(shown(1_796_136_844).as_deref(), Some("2026-12-01"));
    }

    #[test]
    fn a_second_after_the_last_day_of_year_9999_is_no_day() {
        // 9999-12-31T23:59:59Z is 253402300799.
        assert_eq!(shown(253_402_300_799).as_deref(), Some("9999-12-31"));
        assert_eq!(shown(253_402_300_800), None);
        assert_eq!(shown(u64::MAX), None);
    }
}
