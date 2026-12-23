//! Port of the parts of Go's `time` the program uses: instants with a
//! fixed zone offset. There is no local zone and no zone database: a
//! parsed offset stays an offset, and "MST" in a layout parses "UTC" only.
use crate::{Error, ErrorValue, Result};
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// `time.Duration`: nanoseconds, signed.
pub type Duration = i64;
/// `time.Nanosecond`.
pub const NANOSECOND: Duration = 1;
/// `time.Microsecond`.
pub const MICROSECOND: Duration = 1000;
/// `time.Millisecond`.
pub const MILLISECOND: Duration = 1_000_000;
/// `time.Second`.
pub const SECOND: Duration = 1_000_000_000;
/// `time.Minute`.
pub const MINUTE: Duration = 60 * SECOND;
/// `time.Hour`.
pub const HOUR: Duration = 60 * MINUTE;

/// `Duration.String`: "1h2m0.5s", "200ms", "0s".
pub fn duration_string(d: Duration) -> String {
    let u = d.unsigned_abs();
    let sign = if d < 0 { "-" } else { "" };
    // v units of 10^-digits, without trailing zeros in the fraction.
    let decimal = |v: u64, digits: usize| {
        let scale = 10u64.pow(digits as u32);
        let frac = format!("{:0digits$}", v % scale);
        match frac.trim_end_matches('0') {
            "" => format!("{}", v / scale),
            f => format!("{}.{f}", v / scale),
        }
    };
    match u {
        0 => "0s".to_string(),
        1..1_000 => format!("{sign}{u}ns"),
        1_000..1_000_000 => format!("{sign}{}µs", decimal(u, 3)),
        1_000_000..1_000_000_000 => format!("{sign}{}ms", decimal(u, 6)),
        _ => {
            let (m, h) = (u / MINUTE as u64, u / HOUR as u64);
            let s = decimal(u % MINUTE as u64, 9);
            match (h, m) {
                (0, 0) => format!("{sign}{s}s"),
                (0, _) => format!("{sign}{m}m{s}s"),
                _ => format!("{sign}{h}h{}m{s}s", m % 60),
            }
        }
    }
}

/// `time.RFC3339`.
pub const RFC3339: &str = "2006-01-02T15:04:05Z07:00";
/// `time.RFC3339Nano`.
pub const RFC3339_NANO: &str = "2006-01-02T15:04:05.999999999Z07:00";

/// Seconds from 0001-01-01 to 1970-01-01.
const UNIX_EPOCH: i64 = 719_162 * 86_400;
const DAY: i64 = 86_400;

/// `time.Time`. The default is Go's zero time, 0001-01-01T00:00:00Z.
/// Equality and order compare instants (Go's `Equal`, `Before`).
#[derive(Clone, Copy, Default)]
pub struct Time {
    /// Seconds since 0001-01-01T00:00:00Z.
    sec: i64,
    nsec: u32,
    /// Seconds east of UTC, for the accessors and `format`.
    offset: i32,
}

/// Days from 0001-01-01 to a date of the proleptic Gregorian calendar.
fn days_from_civil(y: i128, m: i64, d: i128) -> i128 {
    let y = y - (m <= 2) as i128;
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = ((153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5) as i128 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 306
}

/// The date `days` after 0001-01-01.
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 306;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        yoe + era * 400 + (m <= 2) as i64,
        m,
        doy - (153 * mp + 2) / 5 + 1,
    )
}

fn is_leap(y: i64) -> bool {
    y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)
}

fn days_in(m: i64, y: i64) -> i64 {
    match m {
        2 => 28 + is_leap(y) as i64,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `time.Date` in UTC; values out of range carry over, as in Go.
#[allow(clippy::too_many_arguments)]
pub fn date(year: i64, month: i64, day: i64, hour: i64, min: i64, sec: i64, nsec: i64) -> Time {
    let m = month as i128 - 1;
    let y = year as i128 + m.div_euclid(12);
    let days = days_from_civil(y, m.rem_euclid(12) as i64 + 1, 1) + day as i128 - 1;
    let secs = days * DAY as i128
        + hour as i128 * 3600
        + min as i128 * 60
        + sec as i128
        + nsec.div_euclid(SECOND) as i128;
    Time {
        sec: secs as i64,
        nsec: nsec.rem_euclid(SECOND) as u32,
        offset: 0,
    }
}

/// `time.Now().UTC()`.
pub fn now() -> Time {
    match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
        Ok(d) => unix(d.as_secs() as i64, d.subsec_nanos() as i64),
        Err(e) => unix(
            -(e.duration().as_secs() as i64),
            -(e.duration().subsec_nanos() as i64),
        ),
    }
}

/// `time.Unix(sec, nsec).UTC()`.
pub fn unix(sec: i64, nsec: i64) -> Time {
    Time {
        sec: sec
            .wrapping_add(UNIX_EPOCH)
            .wrapping_add(nsec.div_euclid(SECOND)),
        nsec: nsec.rem_euclid(SECOND) as u32,
        offset: 0,
    }
}

impl Time {
    /// Seconds since 0001-01-01 on the zone's clock.
    fn local(&self) -> i64 {
        self.sec.wrapping_add(self.offset as i64)
    }
    /// `Time.Date`: year, month (1 to 12) and day.
    pub fn date(&self) -> (i64, i64, i64) {
        civil_from_days(self.local().div_euclid(DAY))
    }
    /// `Time.Clock`: hour, minute and second.
    pub fn clock(&self) -> (i64, i64, i64) {
        let s = self.local().rem_euclid(DAY);
        (s / 3600, s / 60 % 60, s % 60)
    }
    /// `Time.Year`.
    pub fn year(&self) -> i64 {
        self.date().0
    }
    /// `Time.Month`, 1 to 12.
    pub fn month(&self) -> i64 {
        self.date().1
    }
    /// `Time.Day`.
    pub fn day(&self) -> i64 {
        self.date().2
    }
    /// `Time.Hour`.
    pub fn hour(&self) -> i64 {
        self.clock().0
    }
    /// `Time.Minute`.
    pub fn minute(&self) -> i64 {
        self.clock().1
    }
    /// `Time.Second`.
    pub fn second(&self) -> i64 {
        self.clock().2
    }
    /// `Time.Nanosecond`.
    pub fn nanosecond(&self) -> i64 {
        self.nsec as i64
    }
    /// `Time.YearDay`, 1 to 366.
    pub fn year_day(&self) -> i64 {
        let (y, m, d) = self.date();
        (1..m).map(|m| days_in(m, y)).sum::<i64>() + d
    }
    /// `Time.Weekday`, 0 (Sunday) to 6.
    pub fn weekday(&self) -> i64 {
        (self.local().div_euclid(DAY) + 1).rem_euclid(7)
    }
    /// `Time.Unix`.
    pub fn unix(&self) -> i64 {
        self.sec.wrapping_sub(UNIX_EPOCH)
    }
    /// `Time.UnixNano`.
    pub fn unix_nano(&self) -> i64 {
        self.unix()
            .wrapping_mul(SECOND)
            .wrapping_add(self.nsec as i64)
    }
    /// `Time.UTC`: the same instant with offset 0.
    pub fn utc(self) -> Time {
        Time { offset: 0, ..self }
    }
    /// `Time.IsZero`.
    pub fn is_zero(&self) -> bool {
        self.sec == 0 && self.nsec == 0
    }
    /// `Time.Before`.
    pub fn before(&self, u: Time) -> bool {
        *self < u
    }
    /// `Time.After`.
    pub fn after(&self, u: Time) -> bool {
        *self > u
    }
    /// `Time.Equal`.
    pub fn equal(&self, u: Time) -> bool {
        *self == u
    }
    /// `Time.Add`.
    #[allow(clippy::should_implement_trait)]
    pub fn add(self, d: Duration) -> Time {
        let n = self.nsec as i64 + d.rem_euclid(SECOND);
        Time {
            sec: self
                .sec
                .wrapping_add(d.div_euclid(SECOND))
                .wrapping_add(n / SECOND),
            nsec: (n % SECOND) as u32,
            offset: self.offset,
        }
    }
    /// `Time.Sub`, held within the limits of a duration.
    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, u: Time) -> Duration {
        let d = (self.sec as i128 - u.sec as i128) * SECOND as i128 + self.nsec as i128
            - u.nsec as i128;
        d.clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }
    /// `Time.AddDate`; days out of range carry over.
    pub fn add_date(self, years: i64, months: i64, days: i64) -> Time {
        let (y, m, d) = self.date();
        let (hh, mm, ss) = self.clock();
        let t = date(
            y.wrapping_add(years),
            m.wrapping_add(months),
            d.wrapping_add(days),
            hh,
            mm,
            ss,
            self.nsec as i64,
        );
        Time {
            sec: t.sec.wrapping_sub(self.offset as i64),
            nsec: t.nsec,
            offset: self.offset,
        }
    }
    /// The time since the last multiple of `d` since the zero time.
    fn past(&self, d: Duration) -> Duration {
        (self.sec as i128 * SECOND as i128 + self.nsec as i128).rem_euclid(d as i128) as i64
    }
    /// `Time.Truncate`: down to a multiple of `d` since the zero time.
    pub fn truncate(self, d: Duration) -> Time {
        if d <= 0 {
            self
        } else {
            self.add(-self.past(d))
        }
    }
    /// `Time.Round`: to the nearest multiple of `d`, halfway values up.
    pub fn round(self, d: Duration) -> Time {
        if d <= 0 {
            return self;
        }
        let r = self.past(d);
        self.add(if (r as i128) * 2 < d as i128 {
            -r
        } else {
            d - r
        })
    }

    /// `Time.Format`.
    pub fn format(&self, layout: &str) -> String {
        let (year, month, day) = self.date();
        let (hour, min, sec) = self.clock();
        let mut out = String::new();
        let mut rest = layout.as_bytes();
        while let (prefix, Some((std, _, suffix))) = next_chunk(rest) {
            out.push_str(&String::from_utf8_lossy(prefix));
            rest = suffix;
            let hour12 = if hour % 12 == 0 { 12 } else { hour % 12 };
            out += &match std {
                Std::Year => pad(year.abs() % 100, 2),
                Std::LongYear => pad(year, 4),
                Std::Month => MONTHS[month as usize - 1][..3].to_string(),
                Std::LongMonth => MONTHS[month as usize - 1].to_string(),
                Std::NumMonth => month.to_string(),
                Std::ZeroMonth => pad(month, 2),
                Std::WeekDay => DAYS[self.weekday() as usize][..3].to_string(),
                Std::LongWeekDay => DAYS[self.weekday() as usize].to_string(),
                Std::Day => day.to_string(),
                Std::UnderDay => format!("{day:>2}"),
                Std::ZeroDay => pad(day, 2),
                Std::UnderYearDay => format!("{:>3}", self.year_day()),
                Std::ZeroYearDay => pad(self.year_day(), 3),
                Std::Hour => pad(hour, 2),
                Std::Hour12 => hour12.to_string(),
                Std::ZeroHour12 => pad(hour12, 2),
                Std::Minute => min.to_string(),
                Std::ZeroMinute => pad(min, 2),
                Std::Second => sec.to_string(),
                Std::ZeroSecond => pad(sec, 2),
                Std::Pm => if hour >= 12 { "PM" } else { "AM" }.to_string(),
                Std::LowerPm => if hour >= 12 { "pm" } else { "am" }.to_string(),
                Std::Zone(z) => self.zone_text(z),
                Std::ZoneName if self.offset == 0 => "UTC".to_string(),
                Std::ZoneName => self.zone_text(Zone {
                    iso: false,
                    colon: false,
                    minutes: true,
                    seconds: false,
                }),
                Std::Frac { digits, trim, sep } => self.fraction(digits, trim, sep),
            };
        }
        out.push_str(&String::from_utf8_lossy(rest));
        out
    }

    fn zone_text(&self, z: Zone) -> String {
        if z.iso && self.offset == 0 {
            return "Z".to_string();
        }
        let zone = self.offset as i64 / 60;
        let abs = if zone < 0 {
            -(self.offset as i64)
        } else {
            self.offset as i64
        };
        let colon = if z.colon { ":" } else { "" };
        let mut s = format!("{}{:02}", if zone < 0 { '-' } else { '+' }, zone.abs() / 60);
        if z.minutes {
            s += &format!("{colon}{:02}", zone.abs() % 60);
        }
        if z.seconds {
            s += &format!("{colon}{}", pad(abs % 60, 2));
        }
        s
    }

    fn fraction(&self, digits: usize, trim: bool, sep: char) -> String {
        if trim && self.nsec == 0 {
            return String::new();
        }
        let mut s = format!("{sep}{:09}", self.nsec);
        s.truncate(1 + digits.min(9));
        if trim {
            s.truncate(s.trim_end_matches('0').len());
            if s.len() == 1 {
                s.clear();
            }
        }
        s
    }
}

impl PartialEq for Time {
    fn eq(&self, u: &Time) -> bool {
        (self.sec, self.nsec) == (u.sec, u.nsec)
    }
}
impl Eq for Time {}
impl PartialOrd for Time {
    fn partial_cmp(&self, u: &Time) -> Option<Ordering> {
        Some(self.cmp(u))
    }
}
impl Ord for Time {
    fn cmp(&self, u: &Time) -> Ordering {
        (self.sec, self.nsec).cmp(&(u.sec, u.nsec))
    }
}
impl Hash for Time {
    fn hash<H: Hasher>(&self, h: &mut H) {
        (self.sec, self.nsec).hash(h);
    }
}
/// Go's `Time.String`.
impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format("2006-01-02 15:04:05.999999999 -0700 MST"))
    }
}
impl fmt::Debug for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// `n` with zeros up to `width` digits, the sign not counted.
fn pad(n: i64, width: usize) -> String {
    format!(
        "{}{:0width$}",
        if n < 0 { "-" } else { "" },
        n.unsigned_abs()
    )
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// The form of a numeric zone.
#[derive(Clone, Copy, PartialEq)]
struct Zone {
    /// "Z" for UTC.
    iso: bool,
    colon: bool,
    minutes: bool,
    seconds: bool,
}

/// One element of a layout.
#[derive(Clone, Copy, PartialEq)]
enum Std {
    Year,
    LongYear,
    Month,
    LongMonth,
    NumMonth,
    ZeroMonth,
    WeekDay,
    LongWeekDay,
    Day,
    UnderDay,
    ZeroDay,
    UnderYearDay,
    ZeroYearDay,
    Hour,
    Hour12,
    ZeroHour12,
    Minute,
    ZeroMinute,
    Second,
    ZeroSecond,
    Pm,
    LowerPm,
    Zone(Zone),
    ZoneName,
    Frac {
        digits: usize,
        trim: bool,
        sep: char,
    },
}

/// The zone forms after their sign or Z, longest match first.
const ZONES: [(&[u8], bool, bool, bool); 5] = [
    // text, colon, minutes, seconds
    (b"070000", false, true, true),
    (b"07:00:00", true, true, true),
    (b"0700", false, true, false),
    (b"07:00", true, true, false),
    (b"07", false, false, false),
];

/// Go's `nextStdChunk`: the text before the first element, then the
/// element, its text and what follows; without one, the whole layout.
#[allow(clippy::type_complexity)]
fn next_chunk(layout: &[u8]) -> (&[u8], Option<(Std, &[u8], &[u8])>) {
    for i in 0..layout.len() {
        let s = &layout[i..];
        let word =
            |w: &[u8]| s.starts_with(w) && !s.get(w.len()).is_some_and(u8::is_ascii_lowercase);
        let (std, n) = match s[0] {
            b'J' if s.starts_with(b"January") => (Std::LongMonth, 7),
            b'J' if word(b"Jan") => (Std::Month, 3),
            b'M' if s.starts_with(b"Monday") => (Std::LongWeekDay, 6),
            b'M' if word(b"Mon") => (Std::WeekDay, 3),
            b'M' if s.starts_with(b"MST") => (Std::ZoneName, 3),
            b'0' if matches!(s.get(1), Some(b'1'..=b'6')) => {
                let all = [
                    Std::ZeroMonth,
                    Std::ZeroDay,
                    Std::ZeroHour12,
                    Std::ZeroMinute,
                    Std::ZeroSecond,
                    Std::Year,
                ];
                (all[(s[1] - b'1') as usize], 2)
            }
            b'0' if s.starts_with(b"002") => (Std::ZeroYearDay, 3),
            b'1' if s.starts_with(b"15") => (Std::Hour, 2),
            b'1' => (Std::NumMonth, 1),
            b'2' if s.starts_with(b"2006") => (Std::LongYear, 4),
            b'2' => (Std::Day, 1),
            b'_' if s.starts_with(b"_2006") => {
                return (&layout[..i + 1], Some((Std::LongYear, &s[1..5], &s[5..])));
            }
            b'_' if s.starts_with(b"_2") => (Std::UnderDay, 2),
            b'_' if s.starts_with(b"__2") => (Std::UnderYearDay, 3),
            b'3' => (Std::Hour12, 1),
            b'4' => (Std::Minute, 1),
            b'5' => (Std::Second, 1),
            b'P' if s.starts_with(b"PM") => (Std::Pm, 2),
            b'p' if s.starts_with(b"pm") => (Std::LowerPm, 2),
            b'-' | b'Z' => match ZONES.iter().find(|z| s[1..].starts_with(z.0)) {
                Some(&(t, colon, minutes, seconds)) => (
                    Std::Zone(Zone {
                        iso: s[0] == b'Z',
                        colon,
                        minutes,
                        seconds,
                    }),
                    1 + t.len(),
                ),
                None => continue,
            },
            b'.' | b',' if matches!(s.get(1), Some(b'0' | b'9')) => {
                let digits = s[1..].iter().take_while(|&&c| c == s[1]).count();
                if s.get(1 + digits).is_some_and(u8::is_ascii_digit) {
                    continue;
                }
                (
                    Std::Frac {
                        digits,
                        trim: s[1] == b'9',
                        sep: s[0] as char,
                    },
                    1 + digits,
                )
            }
            _ => continue,
        };
        return (&layout[..i], Some((std, &s[..n], &s[n..])));
    }
    (layout, None)
}

/// `*time.ParseError`.
pub struct ParseError {
    /// The layout.
    pub layout: String,
    /// The text that does not follow it.
    pub value: Vec<u8>,
    /// The element of the layout at fault.
    pub layout_elem: Vec<u8>,
    /// The text at fault.
    pub value_elem: Vec<u8>,
    /// What is wrong, or "".
    pub message: String,
}

impl ErrorValue for ParseError {
    fn message(&self) -> String {
        if !self.message.is_empty() {
            return format!("parsing time {}{}", quote(&self.value), self.message);
        }
        format!(
            "parsing time {} as {}: cannot parse {} as {}",
            quote(&self.value),
            quote(self.layout.as_bytes()),
            quote(&self.value_elem),
            quote(&self.layout_elem)
        )
    }
}

/// The package's own quoting: a byte outside printable ASCII is `\xNN`.
fn quote(s: &[u8]) -> String {
    let mut out = String::from("\"");
    for &c in s {
        match c {
            0x80.. | 0..0x20 => out += &format!("\\x{c:02x}"),
            b'"' | b'\\' => {
                out.push('\\');
                out.push(c as char);
            }
            _ => out.push(c as char),
        }
    }
    out.push('"');
    out
}

/// Why an element does not parse.
enum Bad {
    /// It has not the element's form.
    Form,
    /// The named field is out of range.
    Range(&'static str),
}
type Part<'a, T> = std::result::Result<(T, &'a [u8]), Bad>;

fn digit(s: &[u8], i: usize) -> bool {
    s.get(i).is_some_and(u8::is_ascii_digit)
}

/// One or two digits, two when `fixed`.
fn number(s: &[u8], fixed: bool) -> Part<'_, i64> {
    match (digit(s, 0), digit(s, 1)) {
        (true, true) => Ok(((s[0] - b'0') as i64 * 10 + (s[1] - b'0') as i64, &s[2..])),
        (true, false) if !fixed => Ok(((s[0] - b'0') as i64, &s[1..])),
        _ => Err(Bad::Form),
    }
}

/// A number up to `max`, else the range error `name`.
fn within<'a>(s: &'a [u8], fixed: bool, max: i64, name: &'static str) -> Part<'a, i64> {
    let (n, rest) = number(s, fixed)?;
    if n > max {
        Err(Bad::Range(name))
    } else {
        Ok((n, rest))
    }
}

/// The index of the name `s` starts with, in any case.
fn lookup<'a>(names: &[&str], len: Option<usize>, s: &'a [u8]) -> Part<'a, i64> {
    for (i, name) in names.iter().enumerate() {
        let name = &name.as_bytes()[..len.unwrap_or(name.len())];
        if s.len() >= name.len() && s[..name.len()].eq_ignore_ascii_case(name) {
            return Ok((i as i64, &s[name.len()..]));
        }
    }
    Err(Bad::Form)
}

/// Nanoseconds from a separator and digits; those past the ninth are dropped.
fn nanoseconds(s: &[u8]) -> std::result::Result<i64, Bad> {
    if !matches!(s.first(), Some(b'.' | b',')) {
        return Err(Bad::Form);
    }
    let d = &s[1..s.len().min(10)];
    // Go reads the digits with its atoi, which takes a sign.
    let (sign, d9) = match d {
        [c @ (b'-' | b'+'), t @ ..] => (*c, t),
        _ => (b'+', d),
    };
    if !d9.iter().all(u8::is_ascii_digit) {
        return Err(Bad::Form);
    }
    let n = d9.iter().fold(0, |n, &c| n * 10 + (c - b'0') as i64);
    if sign == b'-' && n > 0 {
        return Err(Bad::Range("fractional second"));
    }
    Ok(n * 10i64.pow(9 - d.len() as u32))
}

/// The digits of a fraction, with their separator.
fn fraction_len(s: &[u8]) -> usize {
    1 + s[1..].iter().take_while(|c| c.is_ascii_digit()).count()
}

/// Skips the literal `prefix`: a space in it matches any number of them.
fn skip<'a>(mut value: &'a [u8], mut prefix: &[u8]) -> (&'a [u8], bool) {
    let trim = |s: &[u8]| s.iter().take_while(|&&c| c == b' ').count();
    while let Some(&p) = prefix.first() {
        if p == b' ' {
            if value.first().is_some_and(|&c| c != b' ') {
                return (value, false);
            }
            prefix = &prefix[trim(prefix)..];
            value = &value[trim(value)..];
            continue;
        }
        if value.first() != Some(&p) {
            return (value, false);
        }
        prefix = &prefix[1..];
        value = &value[1..];
    }
    (value, true)
}

/// Seconds east of UTC.
fn zone_offset(z: Zone, s: &[u8]) -> Part<'_, i64> {
    let sep = z.colon as usize;
    let len = 3 + if z.minutes { 2 + sep } else { 0 } + if z.seconds { 2 + sep } else { 0 };
    if s.len() < len || z.colon && (s[3] != b':' || z.seconds && s[6] != b':') {
        return Err(Bad::Form);
    }
    let field = |on: bool, at: usize| {
        if on {
            number(&s[at..at + 2], true).map(|n| n.0)
        } else {
            Ok(0)
        }
    };
    // Go checks the ranges of the fields read before one that is malformed.
    let (mut n, mut bad) = ([0; 3], false);
    for (i, (on, at)) in [(true, 1), (z.minutes, 3 + sep), (z.seconds, 5 + 2 * sep)]
        .into_iter()
        .enumerate()
    {
        match field(on, at) {
            Ok(v) => n[i] = v,
            Err(_) => {
                bad = true;
                break;
            }
        }
    }
    let ranges = [
        (n[2] > 60, "time zone offset second"),
        (n[1] > 60, "time zone offset minute"),
        (n[0] > 24, "time zone offset hour"),
    ];
    if let Some(r) = ranges.iter().find(|r| r.0) {
        return Err(Bad::Range(r.1));
    }
    let secs = (n[0] * 60 + n[1]) * 60 + n[2];
    match s[0] {
        _ if bad => Err(Bad::Form),
        b'+' => Ok((secs, &s[len..])),
        b'-' => Ok((-secs, &s[len..])),
        _ => Err(Bad::Form),
    }
}

/// `time.Parse`; without a zone the time is in UTC.
pub fn parse(layout: &str, value: &str) -> Result<Time> {
    let error = |layout_elem: &[u8], value_elem: &[u8], message: String| {
        Error::of(ParseError {
            layout: layout.to_string(),
            value: value.as_bytes().to_vec(),
            layout_elem: layout_elem.to_vec(),
            value_elem: value_elem.to_vec(),
            message,
        })
    };
    let (mut year, mut hour, mut min, mut sec, mut nsec) = (0i64, 0i64, 0i64, 0i64, 0i64);
    let (mut month, mut day, mut yday) = (None, None, None);
    let (mut am, mut pm, mut offset) = (false, false, None);
    let mut rest = layout.as_bytes();
    let mut v = value.as_bytes();
    loop {
        let (prefix, chunk) = next_chunk(rest);
        let (after, ok) = skip(v, prefix);
        v = after;
        if !ok {
            return Err(error(prefix, v, String::new()));
        }
        let Some((std, text, suffix)) = chunk else {
            if !v.is_empty() {
                return Err(error(b"", v, format!(": extra text: {}", quote(v))));
            }
            break;
        };
        rest = suffix;
        // Reads one element and gives what follows it.
        let mut read = || -> std::result::Result<&[u8], Bad> {
            macro_rules! set {
                ($to:expr, $part:expr) => {{
                    let (n, after) = $part?;
                    $to = n;
                    after
                }};
            }
            Ok(match std {
                Std::Year => {
                    let two = v.get(..2).ok_or(Bad::Form)?;
                    let n = match two {
                        [b'+', d] if d.is_ascii_digit() => (d - b'0') as i64,
                        [b'-', d] if d.is_ascii_digit() => -((d - b'0') as i64),
                        _ => number(two, true)?.0,
                    };
                    year = n + if n >= 69 { 1900 } else { 2000 };
                    &v[2..]
                }
                Std::LongYear => {
                    let y = v
                        .get(..4)
                        .filter(|y| y.iter().all(u8::is_ascii_digit))
                        .ok_or(Bad::Form)?;
                    year = y.iter().fold(0, |n, &c| n * 10 + (c - b'0') as i64);
                    &v[4..]
                }
                Std::Month | Std::LongMonth => {
                    let (i, after) = lookup(&MONTHS, (std == Std::Month).then_some(3), v)?;
                    month = Some(i + 1);
                    after
                }
                Std::NumMonth | Std::ZeroMonth => {
                    let (n, after) = within(v, std == Std::ZeroMonth, 12, "month")?;
                    if n == 0 {
                        return Err(Bad::Range("month"));
                    }
                    month = Some(n);
                    after
                }
                Std::WeekDay => lookup(&DAYS, Some(3), v)?.1,
                Std::LongWeekDay => lookup(&DAYS, None, v)?.1,
                Std::Day | Std::UnderDay | Std::ZeroDay => {
                    let s = if std == Std::UnderDay {
                        v.strip_prefix(b" ").unwrap_or(v)
                    } else {
                        v
                    };
                    let (n, after) = number(s, std == Std::ZeroDay)?;
                    day = Some(n);
                    after
                }
                Std::UnderYearDay | Std::ZeroYearDay => {
                    let mut s = v;
                    for _ in 0..2 {
                        if std == Std::UnderYearDay {
                            s = s.strip_prefix(b" ").unwrap_or(s);
                        }
                    }
                    let n = s.iter().take(3).take_while(|c| c.is_ascii_digit()).count();
                    if n == 0 || std == Std::ZeroYearDay && n != 3 {
                        return Err(Bad::Form);
                    }
                    yday = Some(s[..n].iter().fold(0, |n, &c| n * 10 + (c - b'0') as i64));
                    &s[n..]
                }
                Std::Hour => set!(hour, within(v, false, 23, "hour")),
                Std::Hour12 | Std::ZeroHour12 => {
                    set!(hour, within(v, std == Std::ZeroHour12, 12, "hour"))
                }
                Std::Minute | Std::ZeroMinute => {
                    set!(min, within(v, std == Std::ZeroMinute, 59, "minute"))
                }
                Std::Second | Std::ZeroSecond => {
                    let s = set!(sec, within(v, std == Std::ZeroSecond, 59, "second"));
                    let fraction = matches!(s.first(), Some(b'.' | b',')) && digit(s, 1);
                    // A fraction the layout does not name is taken here.
                    if fraction && !matches!(next_chunk(rest).1, Some((Std::Frac { .. }, ..))) {
                        let n = fraction_len(s);
                        nsec = nanoseconds(&s[..n])?;
                        &s[n..]
                    } else {
                        s
                    }
                }
                Std::Pm | Std::LowerPm => {
                    let names: [&[u8]; 2] = if std == Std::Pm {
                        [b"PM", b"AM"]
                    } else {
                        [b"pm", b"am"]
                    };
                    match v.get(..2) {
                        Some(t) if t == names[0] => pm = true,
                        Some(t) if t == names[1] => am = true,
                        _ => return Err(Bad::Form),
                    }
                    &v[2..]
                }
                Std::Zone(z) if z.iso && v.first() == Some(&b'Z') => {
                    offset = Some(0);
                    &v[1..]
                }
                Std::Zone(z) => {
                    let (n, after) = zone_offset(z, v)?;
                    offset = Some(n);
                    after
                }
                Std::ZoneName => {
                    offset = Some(0);
                    v.strip_prefix(b"UTC").ok_or(Bad::Form)?
                }
                Std::Frac {
                    digits,
                    trim: false,
                    ..
                } => {
                    nsec = nanoseconds(v.get(..1 + digits).ok_or(Bad::Form)?)?;
                    &v[1 + digits..]
                }
                Std::Frac { .. } => {
                    if !matches!(v.first(), Some(b'.' | b',')) || !digit(v, 1) {
                        v
                    } else {
                        let n = fraction_len(v);
                        nsec = nanoseconds(&v[..n])?;
                        &v[n..]
                    }
                }
            })
        };
        match read() {
            Ok(after) => v = after,
            Err(Bad::Range(name)) => return Err(error(text, v, format!(": {name} out of range"))),
            Err(Bad::Form) => return Err(error(text, v, String::new())),
        }
    }
    if pm && hour < 12 {
        hour += 12;
    } else if am && hour == 12 {
        hour = 0;
    }
    if let Some(n) = yday {
        if n < 1 || n > 365 + is_leap(year) as i64 {
            return Err(error(b"", v, ": day-of-year out of range".into()));
        }
        let (mut m, mut d) = (1, n);
        while d > days_in(m, year) {
            d -= days_in(m, year);
            m += 1;
        }
        if month.is_some_and(|x| x != m) {
            return Err(error(b"", v, ": day-of-year does not match month".into()));
        }
        if day.is_some_and(|x| x != d) {
            return Err(error(b"", v, ": day-of-year does not match day".into()));
        }
        (month, day) = (Some(m), Some(d));
    }
    let (month, day) = (month.unwrap_or(1), day.unwrap_or(1));
    if day < 1 || day > days_in(month, year) {
        return Err(error(b"", v, ": day out of range".into()));
    }
    let mut t = date(year, month, day, hour, min, sec, nsec);
    let offset = offset.unwrap_or(0);
    t.sec -= offset;
    t.offset = offset as i32;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar() {
        let epoch = date(1899, 12, 30, 0, 0, 0, 0);
        assert_eq!(
            epoch.add_date(0, 0, 45_000).format("2006-01-02"),
            "2023-03-15"
        );
        assert_eq!(
            (epoch.unix(), date(1970, 1, 1, 0, 0, 0, 0).unix()),
            (-2_209_161_600, 0)
        );
        assert_eq!(
            date(2024, 14, 31, 25, -1, 0, -1).format(RFC3339_NANO),
            "2025-03-04T00:58:59.999999999Z"
        );
        assert!(Time::default().is_zero() && Time::default().format("2006-01-02") == "0001-01-01");
        assert_eq!(
            (
                date(2024, 12, 31, 0, 0, 0, 0).year_day(),
                date(2026, 12, 22, 0, 0, 0, 0).weekday()
            ),
            (366, 2)
        );
        let t = date(2000, 1, 1, 0, 0, 0, 1_500_000_000);
        assert_eq!(
            (t.truncate(SECOND).second(), t.round(SECOND).second()),
            (1, 2)
        );
        assert_eq!(
            (t.sub(date(2000, 1, 1, 0, 0, 0, 0)), t.after(epoch)),
            (1_500_000_000, true)
        );
    }

    #[test]
    fn parsing() {
        let t = parse(RFC3339, "2024-02-29T23:30:00.25-07:00").unwrap();
        assert_eq!(
            (t.hour(), t.utc().format(RFC3339)),
            (23, "2024-03-01T06:30:00Z".into())
        );
        assert_eq!(t.format(RFC3339_NANO), "2024-02-29T23:30:00.25-07:00");
        for (layout, value, want) in [
            (
                "2006-01-02",
                "2023-02-29",
                "parsing time \"2023-02-29\": day out of range",
            ),
            (
                "2006-01-02",
                "2023-13-01",
                "parsing time \"2023-13-01\": month out of range",
            ),
            (
                "2006-01-02",
                "2023-1-01",
                "parsing time \"2023-1-01\" as \"2006-01-02\": cannot parse \"1-01\" as \"01\"",
            ),
            (
                "2006-01-02",
                "2023-01-01x",
                "parsing time \"2023-01-01x\": extra text: \"x\"",
            ),
            (
                "15:04:05",
                "24:00:00",
                "parsing time \"24:00:00\": hour out of range",
            ),
            (
                "2006-01-02T15:04:05Z",
                "2023-01-01T00:00:00é",
                "parsing time \"2023-01-01T00:00:00\\xc3\\xa9\" as \"2006-01-02T15:04:05Z\": cannot parse \"\\xc3\\xa9\" as \"Z\"",
            ),
        ] {
            assert_eq!(parse(layout, value).unwrap_err().to_string(), want);
        }
    }
}

#[cfg(test)]
mod duration_tests {
    use super::*;

    #[test]
    fn duration_strings_are_gos() {
        for (d, want) in [
            (0, "0s"),
            (1, "1ns"),
            (1_100, "1.1µs"),
            (2_200_000, "2.2ms"),
            (200 * MILLISECOND, "200ms"),
            (3_300_000_000, "3.3s"),
            (4 * MINUTE + 5 * SECOND, "4m5s"),
            (4 * MINUTE + 5_001 * MILLISECOND, "4m5.001s"),
            (5 * HOUR + 6 * MINUTE + 7_001 * MILLISECOND, "5h6m7.001s"),
            (8 * MINUTE + 1, "8m0.000000001s"),
            (2 * MINUTE, "2m0s"),
            (i64::MAX, "2562047h47m16.854775807s"),
            (i64::MIN, "-2562047h47m16.854775808s"),
        ] {
            assert_eq!(duration_string(d), want);
        }
    }
}
