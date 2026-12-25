// SPDX-License-Identifier: Apache-2.0
//! Days since 1970 in UTC, and the months they are in.

pub fn of(ms: i64) -> i64 {
    ms.div_euclid(86_400_000)
}

/// Year, month and day of the month.
fn date(day: i64) -> (i64, i64, i64) {
    let z = day + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

pub fn name(day: i64) -> String {
    let (y, m, d) = date(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The first day of the period `day` is in, and the first of the next one.
pub fn period(kind: &str, day: i64) -> (i64, i64) {
    if kind != "month" {
        return (day, day + 1);
    }
    let first = day - date(day).2 + 1;
    (first, (first + 28..=first + 31).find(|d| date(*d).2 == 1).unwrap_or(first + 31))
}

#[cfg(test)]
mod tests {
    #[test]
    fn months_have_their_length() {
        // 1 February of a leap year, and 31 December
        assert_eq!((super::name(19_754), super::period("month", 19_782)), ("2024-02-01".into(), (19_754, 19_783)));
        assert_eq!((super::name(20_818), super::period("month", 20_818)), ("2026-12-31".into(), (20_788, 20_819)));
        assert_eq!(super::period("day", 5), (5, 6));
    }
}
