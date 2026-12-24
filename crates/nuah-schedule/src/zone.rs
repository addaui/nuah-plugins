// SPDX-License-Identifier: Apache-2.0
//! The hour in a city, read from the time zone list of the computer (RFC 9636, `/usr/share/zoneinfo`): the operating system keeps it up to
//! date when a country changes its clocks, so no copy of it is shipped here.

use std::path::Path;

const DAY: i64 = 86_400;
const PLACES: [&str; 3] = ["/usr/share/zoneinfo", "/usr/lib/zoneinfo", "/usr/share/lib/zoneinfo"];

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
pub fn days_of(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
/// Year, month and day of a day number.
pub fn date_of(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}
/// 1 is Monday, 7 is Sunday.
pub fn weekday(days: i64) -> i64 {
    (days + 3).rem_euclid(7) + 1
}
pub fn month_length(y: i64, m: i64) -> i64 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    days_of(ny, nm, 1) - days_of(y, m, 1)
}

/// When a rule for the years after the list changes the clocks.
#[derive(Debug, Clone, PartialEq)]
enum On {
    /// The nth weekday (0 is Sunday) of a month; the fifth is the last.
    Nth(i64, i64, i64),
    /// Day of the year, 29 February never counted.
    Julian(i64),
    /// Day of the year from 0, 29 February counted.
    Day(i64),
}
#[derive(Debug, Clone, PartialEq)]
struct Change {
    on: On,
    at: i64,
}
impl Change {
    fn local(&self, y: i64) -> i64 {
        let jan = days_of(y, 1, 1);
        let day = match self.on {
            On::Julian(n) => jan + n - 1 + i64::from(n >= 60 && month_length(y, 2) == 29),
            On::Day(n) => jan + n,
            On::Nth(m, n, w) => {
                let first = days_of(y, m, 1);
                let d = first + (w - weekday(first) % 7).rem_euclid(7) + (n - 1) * 7;
                if d >= first + month_length(y, m) { d - 7 } else { d }
            }
        };
        day * DAY + self.at
    }
}
#[derive(Debug, Clone, PartialEq)]
struct Tail {
    std: i64,
    dst: Option<(i64, Change, Change)>,
}
impl Tail {
    fn at(&self, t: i64) -> i64 {
        let Some((dst, start, end)) = &self.dst else { return self.std };
        let (y, _, _) = date_of((t + self.std).div_euclid(DAY));
        let (a, b) = (start.local(y) - self.std, end.local(y) - dst);
        let summer = if a < b { a <= t && t < b } else { !(b <= t && t < a) };
        if summer { *dst } else { self.std }
    }
    /// The POSIX rule at the end of a file, such as `CET-1CEST,M3.5.0,M10.5.0/3`.
    fn parse(s: &str) -> Option<Tail> {
        fn name(s: &str) -> Option<&str> {
            let n = if s.starts_with('<') { s.find('>')? + 1 } else { s.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(s.len()) };
            (n > 0).then(|| &s[n..])
        }
        fn time(s: &str) -> Option<(i64, &str)> {
            let n = s.find(|c: char| !(c.is_ascii_digit() || ":+-".contains(c))).unwrap_or(s.len());
            let (t, rest) = s.split_at(n);
            let (sign, t) = match t.strip_prefix('-') {
                Some(t) => (-1, t),
                None => (1, t.strip_prefix('+').unwrap_or(t)),
            };
            let mut total = 0;
            for (i, p) in t.split(':').enumerate() {
                total += p.parse::<i64>().ok()? * [3600, 60, 1].get(i)?;
            }
            Some((sign * total, rest))
        }
        fn change(s: &str) -> Option<Change> {
            let (on, at) = s.split_once('/').unwrap_or((s, "2"));
            let on = if let Some(m) = on.strip_prefix('M') {
                let v: Vec<i64> = m.split('.').map(|x| x.parse().ok()).collect::<Option<_>>()?;
                let [m @ 1..=12, n @ 1..=5, d @ 0..=6] = v[..] else { return None };
                On::Nth(m, n, d)
            } else if let Some(j) = on.strip_prefix('J') {
                On::Julian(j.parse().ok()?)
            } else {
                On::Day(on.parse().ok()?)
            };
            Some(Change { on, at: time(at)?.0 })
        }
        let (west, rest) = time(name(s)?)?;
        let std = -west;
        if rest.is_empty() {
            return Some(Tail { std, dst: None });
        }
        let rest = name(rest)?;
        let (dst, rest) = if rest.starts_with(',') { (std + 3600, rest) } else { let (w, r) = time(rest)?; (-w, r) };
        let (a, b) = rest.strip_prefix(',')?.split_once(',')?;
        Some(Tail { std, dst: Some((dst, change(a)?, change(b)?)) })
    }
}

/// How far a place is ahead of UTC, at any time.
#[derive(Debug, Clone)]
pub struct Zone {
    /// From this second on, this many seconds ahead.
    steps: Vec<(i64, i64)>,
    first: i64,
    tail: Option<Tail>,
}

impl Zone {
    /// A place by its name in the list, such as `Asia/Riyadh`. None when the list has no such place, or the computer has no list.
    pub fn named(name: &str) -> Option<Zone> {
        if name == "UTC" {
            return Some(Zone { steps: vec![], first: 0, tail: None });
        }
        let fine = !name.is_empty() && name.len() <= 80 && name.split('/').all(|p| p.starts_with(|c: char| c.is_ascii_alphabetic()) && p.chars().all(|c| c.is_ascii_alphanumeric() || "_+-".contains(c)));
        if !fine {
            return None;
        }
        PLACES.iter().find_map(|p| std::fs::read(Path::new(p).join(name)).ok()).and_then(|b| Zone::read(&b))
    }

    fn read(b: &[u8]) -> Option<Zone> {
        // the first part has 32-bit times, for old programs; the second has the whole list
        let (counts, _) = header(b)?;
        let skip = 44 + body(&counts, 4);
        let b = b.get(skip..)?;
        let (c, version) = header(b)?;
        if version < b'2' {
            return None;
        }
        let [_, _, _, times, types, _] = c;
        let at = 44;
        let kinds = at + times * 8;
        let infos = kinds + times;
        let ahead = |k: usize| Some(i32::from_be_bytes(b.get(infos + k * 6..infos + k * 6 + 4)?.try_into().ok()?) as i64);
        let mut steps = vec![];
        for n in 0..times {
            let t = i64::from_be_bytes(b.get(at + n * 8..at + n * 8 + 8)?.try_into().ok()?);
            let k = *b.get(kinds + n)? as usize;
            if k >= types {
                return None;
            }
            steps.push((t, ahead(k)?));
        }
        let end = b.get(44 + body(&c, 8)..)?;
        let rule = std::str::from_utf8(end).ok()?.trim_matches('\n');
        Some(Zone { steps, first: ahead(0)?, tail: if rule.is_empty() { None } else { Some(Tail::parse(rule)?) } })
    }

    /// Seconds ahead of UTC at a moment (seconds since 1970).
    pub fn ahead(&self, t: i64) -> i64 {
        let n = self.steps.partition_point(|s| s.0 <= t);
        match (n, &self.tail) {
            (n, Some(tail)) if n == self.steps.len() => tail.at(t),
            (0, _) => self.first,
            (n, _) => self.steps[n - 1].1,
        }
    }

    /// The moment a clock on the wall there shows this. A time the clocks show twice is the first of the two; one they jump over is as much
    /// later as they jump.
    pub fn moment(&self, day: i64, minute: i64) -> i64 {
        let wall = day * DAY + minute * 60;
        let (before, after) = (self.ahead(wall - DAY), self.ahead(wall + DAY));
        let hit = [before, after].into_iter().map(|a| (wall - a, a)).filter(|(t, a)| self.ahead(*t) == *a).map(|(t, _)| t).min();
        hit.unwrap_or(wall - before)
    }
}

/// The six counts (isutc, isstd, leap, times, types, chars) and the version.
fn header(b: &[u8]) -> Option<([usize; 6], u8)> {
    if b.get(..4)? != b"TZif" {
        return None;
    }
    let mut c = [0; 6];
    for (n, v) in c.iter_mut().enumerate() {
        *v = u32::from_be_bytes(b.get(20 + n * 4..24 + n * 4)?.try_into().ok()?) as usize;
        if *v > 100_000 {
            return None;
        }
    }
    Some((c, b[4]))
}
fn body(c: &[usize; 6], wide: usize) -> usize {
    let [utc, std, leap, times, types, chars] = c;
    times * (wide + 1) + types * 6 + chars + leap * (wide + 4) + std + utc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_and_dates_go_both_ways() {
        assert_eq!((days_of(1970, 1, 1), weekday(0)), (0, 4));
        assert_eq!((date_of(days_of(2028, 2, 29)), weekday(days_of(2026, 12, 28))), ((2028, 2, 29), 1));
        for d in (-200_000..200_000).step_by(37) {
            let (y, m, n) = date_of(d);
            assert_eq!(days_of(y, m, n), d);
        }
        assert_eq!((month_length(2028, 2), month_length(2100, 2), month_length(2026, 12)), (29, 28, 31));
    }

    #[test]
    fn the_rule_for_later_years_is_read_in_every_form() {
        let t = Tail::parse("CET-1CEST,M3.5.0,M10.5.0/3").unwrap();
        assert_eq!((t.at(days_of(2060, 7, 1) * DAY), t.at(days_of(2060, 1, 1) * DAY)), (7200, 3600));
        // the southern summer goes over the new year
        let s = Tail::parse("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!((s.at(days_of(2060, 7, 1) * DAY), s.at(days_of(2060, 1, 1) * DAY)), (36_000, 39_600));
        assert_eq!(Tail::parse("<+0330>-3:30").unwrap().std, 12_600);
        assert!(Tail::parse("<-02>2<-01>,M3.5.0/-1,M10.5.0/0").is_some());
        assert!(Tail::parse("EST5EDT,J60/2,300").is_some() && Tail::parse("nonsense!").is_none());
    }

    #[test]
    fn only_names_of_the_list_are_opened() {
        for bad in ["", "../../etc/passwd", "/etc/passwd", "Asia/../UTC", "Nowhere/Land", "Asia"] {
            assert!(Zone::named(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn an_hour_shown_twice_is_the_first_and_one_jumped_over_comes_later() {
        let z = Zone::named("Europe/Berlin").expect("this computer has a time zone list");
        // 25 October 2026 at 2:30 is shown twice; 29 March 2026 at 2:30 never
        assert_eq!(z.moment(days_of(2026, 10, 25), 150), days_of(2026, 10, 25) * DAY + 30 * 60);
        assert_eq!(z.moment(days_of(2026, 3, 29), 150), days_of(2026, 3, 29) * DAY + 90 * 60);
    }

    /// Against another reader of the same list; the file is made by the command in the assertion's text.
    #[test]
    fn it_agrees_with_another_reader_when_there_is_one_to_ask() {
        let Ok(path) = std::env::var("NUAH_ZONES") else { return };
        let mut n = 0;
        for l in std::fs::read_to_string(path).unwrap().lines() {
            let v: Vec<&str> = l.split(' ').collect();
            let (t, ahead): (i64, i64) = (v[1].parse().unwrap(), v[2].parse().unwrap());
            assert_eq!(Zone::named(v[0]).unwrap_or_else(|| panic!("{}", v[0])).ahead(t), ahead, "{l}");
            n += 1;
        }
        println!("agreed {n} times");
        assert!(n > 1000);
    }
}
