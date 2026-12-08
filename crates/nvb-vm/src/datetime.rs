//! NVB DateTime / TimeSpan. DateTime is a wall-clock value in microseconds since 1970-01-01.
use crate::value::*;

pub const US_SEC: i64 = 1_000_000;
pub const US_MIN: i64 = 60 * US_SEC;
pub const US_HOUR: i64 = 60 * US_MIN;
pub const US_DAY: i64 = 24 * US_HOUR;

pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => if is_leap(y) { 29 } else { 28 },
    }
}

pub struct Parts {
    pub year: i64,
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub micro: i64,
}

pub fn split(t: i64) -> Parts {
    let days = t.div_euclid(US_DAY);
    let rem = t.rem_euclid(US_DAY);
    let (y, m, d) = civil_from_days(days);
    Parts { year: y, month: m, day: d, hour: rem / US_HOUR, minute: rem % US_HOUR / US_MIN, second: rem % US_MIN / US_SEC, micro: rem % US_SEC }
}

pub fn make(y: i64, m: i64, d: i64, h: i64, mi: i64, s: i64, us: i64) -> Result<i64, RtErr> {
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || d < 1 || d > days_in_month(y, m) || !(0..24).contains(&h) || !(0..60).contains(&mi) || !(0..60).contains(&s) {
        return rt("ArgumentException", format!("invalid date/time: {}-{}-{} {}:{}:{}", y, m, d, h, mi, s));
    }
    Ok(days_from_civil(y, m, d) * US_DAY + h * US_HOUR + mi * US_MIN + s * US_SEC + us)
}

pub fn local_offset() -> i64 {
    use chrono::Offset;
    chrono::Local::now().offset().fix().local_minus_utc() as i64 * US_SEC
}

pub fn utc_now() -> i64 {
    let d = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_micros() as i64).unwrap_or(0);
    d
}

pub fn format(t: i64, fmt: &str) -> String {
    let p = split(t);
    let chars: Vec<char> = fmt.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let run = |c: char, i: usize| chars[i..].iter().take_while(|x| **x == c).count();
    while i < chars.len() {
        let c = chars[i];
        let n = run(c, i);
        match c {
            'y' => {
                if n >= 4 { out.push_str(&format!("{:04}", p.year)) } else { out.push_str(&format!("{:02}", p.year % 100)) }
            }
            'M' if n >= 3 => {
                const NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
                let full = NAMES[(p.month - 1) as usize];
                out.push_str(if n >= 4 { full } else { &full[..3] });
            }
            'M' => out.push_str(&if n >= 2 { format!("{:02}", p.month) } else { p.month.to_string() }),
            'd' if n >= 3 => {
                const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
                let full = DAYS[(t.div_euclid(US_DAY) + 4).rem_euclid(7) as usize];
                out.push_str(if n >= 4 { full } else { &full[..3] });
            }
            'd' => out.push_str(&if n >= 2 { format!("{:02}", p.day) } else { p.day.to_string() }),
            'H' => out.push_str(&if n >= 2 { format!("{:02}", p.hour) } else { p.hour.to_string() }),
            'h' => {
                let h = if p.hour % 12 == 0 { 12 } else { p.hour % 12 };
                out.push_str(&if n >= 2 { format!("{:02}", h) } else { h.to_string() })
            }
            'm' => out.push_str(&if n >= 2 { format!("{:02}", p.minute) } else { p.minute.to_string() }),
            's' => out.push_str(&if n >= 2 { format!("{:02}", p.second) } else { p.second.to_string() }),
            'f' => {
                let digits = format!("{:06}", p.micro);
                out.push_str(&digits[..n.min(6)]);
            }
            't' => out.push_str(if p.hour < 12 { "AM" } else { "PM" }),
            '\'' => {
                let mut j = i + 1;
                while j < chars.len() && chars[j] != '\'' {
                    out.push(chars[j]);
                    j += 1;
                }
                i = j + 1;
                continue;
            }
            _ => {
                for _ in 0..n {
                    out.push(c);
                }
            }
        }
        i += n;
    }
    out
}

pub fn span_to_string(t: i64) -> String {
    let neg = t < 0;
    let a = t.unsigned_abs() as i64;
    let days = a / US_DAY;
    let rem = a % US_DAY;
    let (h, m, s, us) = (rem / US_HOUR, rem % US_HOUR / US_MIN, rem % US_MIN / US_SEC, rem % US_SEC);
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    if days > 0 {
        out.push_str(&format!("{}.", days));
    }
    out.push_str(&format!("{:02}:{:02}:{:02}", h, m, s));
    if us > 0 {
        out.push_str(&format!(".{:06}", us).trim_end_matches('0').to_string());
    }
    out
}

pub fn parse(text: &str) -> Result<i64, RtErr> {
    let bad = || RtErr { kind: "FormatException", message: format!("'{}' is not a valid date/time (expected yyyy-MM-dd[ HH:mm[:ss[.fff]]])", text) };
    let t = text.trim().replace('/', "-");
    let (date, time) = match t.split_once(|c| c == ' ' || c == 'T') {
        Some((d, tm)) => (d.to_string(), Some(tm.trim_end_matches('Z').to_string())),
        None => (t.clone(), None),
    };
    let dp: Vec<&str> = date.split('-').collect();
    if dp.len() != 3 {
        return Err(bad());
    }
    let n = |s: &str| s.parse::<i64>().map_err(|_| bad());
    let (y, m, d) = (n(dp[0])?, n(dp[1])?, n(dp[2])?);
    let (mut h, mut mi, mut s, mut us) = (0, 0, 0, 0);
    if let Some(tm) = time {
        let (main, frac) = match tm.split_once('.') {
            Some((a, b)) => (a.to_string(), Some(b.to_string())),
            None => (tm.clone(), None),
        };
        let tp: Vec<&str> = main.split(':').collect();
        if tp.len() < 2 || tp.len() > 3 {
            return Err(bad());
        }
        h = n(tp[0])?;
        mi = n(tp[1])?;
        if tp.len() == 3 {
            s = n(tp[2])?;
        }
        if let Some(f) = frac {
            let digits: String = f.chars().take(6).collect();
            us = n(&format!("{:0<6}", digits))?;
        }
    }
    make(y, m, d, h, mi, s, us).map_err(|_| bad())
}

pub fn add_months(t: i64, months: i64) -> i64 {
    let p = split(t);
    let total = p.year * 12 + (p.month - 1) + months;
    let (y, m) = (total.div_euclid(12), total.rem_euclid(12) + 1);
    let d = p.day.min(days_in_month(y, m));
    days_from_civil(y, m, d) * US_DAY + t.rem_euclid(US_DAY)
}

fn num(v: &Value) -> Result<f64, RtErr> {
    v.as_f64().map_or_else(|| rt("InvalidCastException", "a number was expected"), Ok)
}

pub fn call_static(name: &str, a: &[Value]) -> Result<Value, RtErr> {
    let int = |i: usize, d: i64| a.get(i).and_then(|v| v.as_i64()).unwrap_or(d);
    Ok(match name {
        "DateTime.Now" => Value::DateTime(utc_now() + local_offset()),
        "DateTime.UtcNow" => Value::DateTime(utc_now()),
        "DateTime.Today" => {
            let n = utc_now() + local_offset();
            Value::DateTime(n - n.rem_euclid(US_DAY))
        }
        "DateTime.Create" => Value::DateTime(make(int(0, 1), int(1, 1), int(2, 1), int(3, 0), int(4, 0), int(5, 0), 0)?),
        "DateTime.Parse" => Value::DateTime(parse(&a[0].display())?),
        "DateTime.FromUnixSeconds" => Value::DateTime(int(0, 0) * US_SEC),
        "DateTime.IsLeapYear" => Value::Bool(is_leap(int(0, 1))),
        "DateTime.DaysInMonth" => Value::Int(days_in_month(int(0, 1), int(1, 1)) as i32),
        "TimeSpan.Zero" => Value::TimeSpan(0),
        "TimeSpan.FromDays" => Value::TimeSpan((num(&a[0])? * US_DAY as f64).round() as i64),
        "TimeSpan.FromHours" => Value::TimeSpan((num(&a[0])? * US_HOUR as f64).round() as i64),
        "TimeSpan.FromMinutes" => Value::TimeSpan((num(&a[0])? * US_MIN as f64).round() as i64),
        "TimeSpan.FromSeconds" => Value::TimeSpan((num(&a[0])? * US_SEC as f64).round() as i64),
        "TimeSpan.FromMilliseconds" => Value::TimeSpan((num(&a[0])? * 1000.0).round() as i64),
        _ => return rt("InvalidOperationException", format!("unknown built-in '{}'", name)),
    })
}

pub fn get_prop(v: &Value, name: &str) -> Result<Value, RtErr> {
    match v {
        Value::DateTime(t) => {
            let p = split(*t);
            Ok(match name {
                "year" => Value::Int(p.year as i32),
                "month" => Value::Int(p.month as i32),
                "day" => Value::Int(p.day as i32),
                "hour" => Value::Int(p.hour as i32),
                "minute" => Value::Int(p.minute as i32),
                "second" => Value::Int(p.second as i32),
                "millisecond" => Value::Int((p.micro / 1000) as i32),
                "dayofweek" => Value::Int((t.div_euclid(US_DAY) + 4).rem_euclid(7) as i32),
                "dayofyear" => Value::Int((t.div_euclid(US_DAY) - days_from_civil(p.year, 1, 1) + 1) as i32),
                "date" => Value::DateTime(t - t.rem_euclid(US_DAY)),
                "timeofday" => Value::TimeSpan(t.rem_euclid(US_DAY)),
                _ => return rt("InvalidOperationException", format!("DateTime has no property '{}'", name)),
            })
        }
        Value::TimeSpan(t) => {
            let a = t.unsigned_abs() as i64;
            let sign = if *t < 0 { -1 } else { 1 };
            Ok(match name {
                "totaldays" => Value::Double(*t as f64 / US_DAY as f64),
                "totalhours" => Value::Double(*t as f64 / US_HOUR as f64),
                "totalminutes" => Value::Double(*t as f64 / US_MIN as f64),
                "totalseconds" => Value::Double(*t as f64 / US_SEC as f64),
                "totalmilliseconds" => Value::Double(*t as f64 / 1000.0),
                "days" => Value::Int((sign * (a / US_DAY)) as i32),
                "hours" => Value::Int((sign * (a % US_DAY / US_HOUR)) as i32),
                "minutes" => Value::Int((sign * (a % US_HOUR / US_MIN)) as i32),
                "seconds" => Value::Int((sign * (a % US_MIN / US_SEC)) as i32),
                "milliseconds" => Value::Int((sign * (a % US_SEC / 1000)) as i32),
                _ => return rt("InvalidOperationException", format!("TimeSpan has no property '{}'", name)),
            })
        }
        _ => rt("InvalidOperationException", "not a date/time value"),
    }
}

pub fn call_method(v: &Value, name: &str, a: &[Value]) -> Result<Value, RtErr> {
    match v {
        Value::DateTime(t) => Ok(match name {
            "adddays" => Value::DateTime(t + (num(&a[0])? * US_DAY as f64).round() as i64),
            "addhours" => Value::DateTime(t + (num(&a[0])? * US_HOUR as f64).round() as i64),
            "addminutes" => Value::DateTime(t + (num(&a[0])? * US_MIN as f64).round() as i64),
            "addseconds" => Value::DateTime(t + (num(&a[0])? * US_SEC as f64).round() as i64),
            "addmilliseconds" => Value::DateTime(t + (num(&a[0])? * 1000.0).round() as i64),
            "addmonths" => Value::DateTime(add_months(*t, a[0].as_i64().unwrap_or(0))),
            "addyears" => Value::DateTime(add_months(*t, a[0].as_i64().unwrap_or(0) * 12)),
            "tostring" => Value::str(format(*t, &a.first().map(|f| f.display()).unwrap_or_else(|| "yyyy-MM-dd HH:mm:ss".into()))),
            "touniversaltime" => Value::DateTime(t - local_offset()),
            "tolocaltime" => Value::DateTime(t + local_offset()),
            "tounixseconds" => Value::Long(t.div_euclid(US_SEC)),
            _ => return rt("InvalidOperationException", format!("DateTime has no method '{}'", name)),
        }),
        Value::TimeSpan(t) => Ok(match name {
            "tostring" => Value::str(span_to_string(*t)),
            "negate" => Value::TimeSpan(-t),
            "abs" => Value::TimeSpan(t.abs()),
            _ => return rt("InvalidOperationException", format!("TimeSpan has no method '{}'", name)),
        }),
        _ => rt("InvalidOperationException", "not a date/time value"),
    }
}

/// Arithmetic on temporal values; None when the operands are not temporal.
pub fn arith(op: char, a: &Value, b: &Value) -> Option<Result<Value, RtErr>> {
    use Value::*;
    let ovf = || RtErr { kind: "OverflowException", message: "date/time arithmetic overflow".into() };
    let r = match (op, a, b) {
        ('+', DateTime(x), TimeSpan(y)) | ('+', TimeSpan(y), DateTime(x)) => x.checked_add(*y).map(DateTime),
        ('-', DateTime(x), TimeSpan(y)) => x.checked_sub(*y).map(DateTime),
        ('-', DateTime(x), DateTime(y)) => x.checked_sub(*y).map(TimeSpan),
        ('+', TimeSpan(x), TimeSpan(y)) => x.checked_add(*y).map(TimeSpan),
        ('-', TimeSpan(x), TimeSpan(y)) => x.checked_sub(*y).map(TimeSpan),
        ('*', TimeSpan(x), n) | ('*', n, TimeSpan(x)) if n.as_f64().is_some() => Some(TimeSpan((*x as f64 * n.as_f64().unwrap()).round() as i64)),
        ('/', TimeSpan(x), n) if n.as_f64().is_some() => Some(TimeSpan((*x as f64 / n.as_f64().unwrap()).round() as i64)),
        _ => return None,
    };
    Some(r.ok_or_else(ovf))
}
