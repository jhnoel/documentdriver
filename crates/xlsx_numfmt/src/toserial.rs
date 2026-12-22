use crate::*;

/// ToSerial converts the ISO text of a plan's date or time value to a
/// cell serial (chunk K3): "2024-03-01" and "2024-03-01T13:30:00" to days
/// since the date system's epoch (date1904 selects the 1904 system; the
/// 1900 system counts Excel's fictitious 1900-02-29, so 1900-03-01 is
/// 61), "13:30:00" to the fraction of a day. It is Serial's inverse:
/// Serial(ToSerial(s), date1904, k).Text == s for the kind k of s. It
/// reports false for text that is not exactly one of the three forms,
/// a date that is not a calendar date, a time past 23:59:59, and a date
/// before the system's first unambiguous day (1900-03-01; 1904-01-01) or
/// after 9999-12-31.
pub fn to_serial(text: &str, date1904: bool) -> Option<f64> {
    let layout = match text.len() {
        10 => "2006-01-02",
        19 => "2006-01-02T15:04:05",
        8 => "15:04:05",
        _ => return None,
    };
    let value = gostd::time::parse(layout, text).ok()?;
    if value.format(layout) != text {
        return None;
    }
    let seconds = value.hour() * 3600 + value.minute() * 60 + value.second();
    let fraction = seconds as f64 / 86400.0;
    if layout == "15:04:05" {
        return Some(fraction);
    }
    let (epoch, first) = if date1904 {
        (epoch1904(), epoch1904())
    } else {
        (epoch1900(), epoch1900().add_date(0, 0, DATE1900_LOW))
    };
    if value.before(first) || value.year() > 9999 {
        return None;
    }
    let days = (value.unix() - epoch.unix()) / 86400;
    Some(days as f64 + fraction)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// kind is the kind of an accepted text, by its length.
    fn kind(text: &str) -> Kind {
        match text.len() {
            8 => Kind::Time,
            10 => Kind::Date,
            _ => Kind::DateTime,
        }
    }

    #[test]
    fn values() {
        for (text, d, want) in [
            ("2024-03-01", false, Some(45352.0)),
            ("2024-03-01T13:30:00", false, Some(45352.5625)),
            ("13:30:00", false, Some(0.5625)),
            ("1900-03-01", false, Some(61.0)),
            ("1904-01-01", true, Some(0.0)),
            ("1900-02-28", false, None),
            ("2024-02-30", false, None),
            ("2024-3-1", false, None),
            ("24:00:00", false, None),
            ("10000-01-01", false, None),
        ] {
            let got = to_serial(text, d);
            assert_eq!(got, want, "{text}");
            if let Some(v) = got {
                assert_eq!(
                    serial(v, d, kind(text)).map(|v| v.text).as_deref(),
                    Some(text)
                );
            }
        }
    }

    #[test]
    fn boundaries() {
        for (text, d, ok) in [
            ("1900-03-01T00:00:00", false, true),
            ("1904-01-01T00:00:00", true, true),
            ("1903-12-31T23:59:59", true, false),
            ("9999-12-31T23:59:59", false, true),
            ("9999-12-31T23:59:59", true, true),
            ("23:59:59", false, true),
            ("2000-02-29", false, true),
            ("1900-02-29", false, false),
            ("2024-01-01T12:60:00", false, false),
            ("2024-01-01t12:00:00", false, false),
            ("2024-01-01T12:00:00Z", false, false),
            ("12:00:60", false, false),
            ("", false, false),
            ("€€€€", false, false),
        ] {
            let got = to_serial(text, d);
            assert_eq!(got.is_some(), ok, "{text}");
            if let Some(v) = got {
                assert_eq!(
                    serial(v, d, kind(text)).map(|v| v.text).as_deref(),
                    Some(text)
                );
            }
        }
    }
}
