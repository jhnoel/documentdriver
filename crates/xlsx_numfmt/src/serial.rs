use crate::*;

/// Value is a date or time read from a serial.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Value {
    /// Key is "date" for the Date and DateTime kinds (a date serial) and
    /// "time" for the Time kind (a fraction of a day).
    pub key: String,
    /// Text is the value in its text form.
    pub text: String,
}

/// The 1900 system has no 1900-02-29: serials below 61 are ambiguous
/// (Excel's fake 1900-02-29 shifts the days before 1900-03-01), so
/// they are refused. Serial 61 is 1900-03-01 and 2958465 is 9999-12-31.
pub(crate) const DATE1900_LOW: i64 = 61;
pub(crate) const DATE1900_HI: i64 = 2958466;

/// The 1904 system starts at serial 0 (1904-01-01) and ends at 2957003
/// (9999-12-31).
pub(crate) const DATE1904_LOW: i64 = 0;
pub(crate) const DATE1904_HI: i64 = 2957004;

/// The two date systems' epochs: serial 0 of the 1900 system is
/// 1899-12-30 (so 1900-03-01, past Excel's fictitious 1900-02-29, is
/// date1900Low) and of the 1904 system 1904-01-01.
pub(crate) fn epoch1900() -> gostd::time::Time {
    gostd::time::date(1899, 12, 30, 0, 0, 0, 0)
}

/// epoch1904 is serial 0 of the 1904 system.
pub(crate) fn epoch1904() -> gostd::time::Time {
    gostd::time::date(1904, 1, 1, 0, 0, 0, 0)
}

/// Serial converts the serial v of a cell whose number format classifies
/// as k to its text form. date1904 selects the 1904 date system; the Time
/// kind is the same in either. It reports false when the kind holds no date
/// or time, or when v is not a valid serial for the kind and date system.
///
/// v is rounded to the nearest whole second, halves away from zero, before
/// its date and time are split, so a value at 23:59:59.6 rolls into the
/// next day.
pub fn serial(v: f64, date1904: bool, k: Kind) -> Option<Value> {
    if !matches!(k, Kind::Time | Kind::Date | Kind::DateTime) || !finite_non_neg(v) {
        return None;
    }
    if k == Kind::Time {
        return Some(Value {
            key: "time".to_string(),
            text: time_of_day(v),
        });
    }
    let (lo, hi, epoch) = if date1904 {
        (DATE1904_LOW, DATE1904_HI, epoch1904())
    } else {
        (DATE1900_LOW, DATE1900_HI, epoch1900())
    };
    if v < lo as f64 || v >= hi as f64 {
        return None;
    }
    let (days, secs) = split_serial(v);
    if days >= hi {
        return None;
    }
    let mut text = epoch.add_date(0, 0, days).format("2006-01-02");
    if k == Kind::DateTime {
        text.push('T');
        text.push_str(&hms(secs));
    }
    Some(Value {
        key: "date".to_string(),
        text,
    })
}

/// Hidden reports which part of serial v a date or time form of kind k
/// leaves out: "time" when k is Date and v has a time of day (after
/// rounding to the second, as Serial rounds), "days" when k is Time and v
/// stores one or more whole days (before rounding), and "" otherwise (including DateTime, which
/// shows both, and values Serial refuses).
pub fn hidden(v: f64, k: Kind) -> String {
    if !finite_non_neg(v) {
        return String::new();
    }
    let (_, secs) = split_serial(v);
    match k {
        Kind::Date if secs != 0 => "time",
        Kind::Time if v.floor() >= 1.0 => "days",
        _ => "",
    }
    .to_string()
}

/// finiteNonNeg reports whether v is finite and not negative.
pub(crate) fn finite_non_neg(v: f64) -> bool {
    v.is_finite() && v >= 0.0
}

/// splitSerial rounds v to the nearest whole second, halves away from zero,
/// and returns it as whole days and seconds into the day, carrying a
/// rounding that reaches a full day into the next one.
pub(crate) fn split_serial(v: f64) -> (i64, i64) {
    let mut whole = v.floor();
    let mut s = ((v - whole) * 86400.0).round() as i64;
    if s == 86400 {
        whole += 1.0;
        s = 0;
    }
    (whole as i64, s)
}

/// timeOfDay is the fractional part of v as "HH:MM:SS", rounded to the
/// nearest whole second (halves away from zero). A rounding that reaches
/// midnight wraps to 00:00:00: a Time has no date to carry into.
pub(crate) fn time_of_day(v: f64) -> String {
    hms(split_serial(v).1)
}

/// hms formats seconds into a day as "HH:MM:SS".
pub(crate) fn hms(secs: i64) -> String {
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn serials() {
        for (name, v, date1904, k, want) in [
            ("general", 0.0, false, General, None),
            ("number", 0.0, false, Number, None),
            ("text", 0.0, false, Text, None),
            ("duration", 0.0, false, Duration, None),
            ("time zero", 0.0, false, Time, Some(("time", "00:00:00"))),
            (
                "time quarter",
                0.25,
                false,
                Time,
                Some(("time", "06:00:00")),
            ),
            ("time half", 0.5, true, Time, Some(("time", "12:00:00"))),
            (
                "time near end wraps",
                0.9999953703703704,
                false,
                Time,
                Some(("time", "00:00:00")),
            ),
            (
                "time whole day",
                1.0,
                false,
                Time,
                Some(("time", "00:00:00")),
            ),
            (
                "time one and a half",
                1.5,
                false,
                Time,
                Some(("time", "12:00:00")),
            ),
            (
                "time two and a quarter",
                2.25,
                true,
                Time,
                Some(("time", "06:00:00")),
            ),
            (
                "time half second rounds away",
                0.5 / 86400.0,
                false,
                Time,
                Some(("time", "00:00:01")),
            ),
            ("time negative", -0.5, false, Time, None),
            ("time nan", f64::NAN, false, Time, None),
            ("time inf", f64::INFINITY, false, Time, None),
            (
                "1900 date 61",
                61.0,
                false,
                Date,
                Some(("date", "1900-03-01")),
            ),
            (
                "1900 datetime 61",
                61.0,
                false,
                DateTime,
                Some(("date", "1900-03-01T00:00:00")),
            ),
            (
                "1900 date noon",
                61.5,
                false,
                Date,
                Some(("date", "1900-03-01")),
            ),
            (
                "1900 datetime noon",
                61.5,
                false,
                DateTime,
                Some(("date", "1900-03-01T12:00:00")),
            ),
            (
                "1900 datetime half second",
                61.0 + 0.5 / 86400.0,
                false,
                DateTime,
                Some(("date", "1900-03-01T00:00:01")),
            ),
            (
                "1900 date rollover",
                61.0 + 86399.6 / 86400.0,
                false,
                Date,
                Some(("date", "1900-03-02")),
            ),
            (
                "1900 datetime rollover",
                61.0 + 86399.6 / 86400.0,
                false,
                DateTime,
                Some(("date", "1900-03-02T00:00:00")),
            ),
            (
                "1900 last date",
                2958465.0,
                false,
                Date,
                Some(("date", "9999-12-31")),
            ),
            (
                "1900 last datetime",
                2958465.99999,
                false,
                DateTime,
                Some(("date", "9999-12-31T23:59:59")),
            ),
            ("1900 serial 60", 60.0, false, Date, None),
            ("1900 serial 1", 1.0, false, Date, None),
            ("1900 serial 0", 0.0, false, Date, None),
            ("1900 past end", 2958466.0, false, Date, None),
            (
                "1900 past end datetime",
                2958465.99999537,
                false,
                DateTime,
                None,
            ),
            ("1904 date 0", 0.0, true, Date, Some(("date", "1904-01-01"))),
            (
                "1904 datetime 0",
                0.0,
                true,
                DateTime,
                Some(("date", "1904-01-01T00:00:00")),
            ),
            (
                "1904 datetime quarter",
                0.25,
                true,
                DateTime,
                Some(("date", "1904-01-01T06:00:00")),
            ),
            (
                "1904 last date",
                2957003.0,
                true,
                Date,
                Some(("date", "9999-12-31")),
            ),
            ("1904 past end", 2957004.0, true, Date, None),
            ("1904 negative", -0.5, true, Date, None),
            ("date nan", f64::NAN, false, Date, None),
            ("datetime inf", f64::INFINITY, false, DateTime, None),
            ("date negative", -1.0, false, Date, None),
        ] {
            let want = want.map(|(key, text)| Value {
                key: key.to_string(),
                text: text.to_string(),
            });
            assert_eq!(serial(v, date1904, k), want, "{name}");
        }
    }

    #[test]
    fn hidden_parts() {
        for (v, k, want) in [
            (45000.0, Date, ""),
            (45000.5, Date, "time"),
            (45000.0000001, Date, ""),
            (45000.5, DateTime, ""),
            (0.5, Time, ""),
            (1.5, Time, "days"),
            (0.9999999, Time, ""),
            (-1.0, Date, ""),
            (45000.5, Number, ""),
        ] {
            assert_eq!(hidden(v, k), want, "{v} {k:?}");
        }
    }
}
