fn parse_tz_offset_minutes(tz: &str) -> Option<i32> {
    if !tz.is_ascii() {
        return None;
    }
    if tz.eq_ignore_ascii_case("Z") {
        return Some(0);
    }
    let bytes = tz.as_bytes();
    let sign = match *bytes.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let rest = tz.get(1..)?;
    let (hh_str, mm_str) = if rest.len() == 5 && rest.as_bytes()[2] == b':' {
        (rest.get(0..2)?, rest.get(3..5)?)
    } else if rest.len() == 4 {
        (rest.get(0..2)?, rest.get(2..4)?)
    } else {
        return None;
    };
    let hh: i32 = hh_str.parse().ok()?;
    let mm: i32 = mm_str.parse().ok()?;
    if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) {
        return None;
    }
    Some(sign * (hh * 60 + mm))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UtcDateTime {
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

fn shift_minutes(mut dt: UtcDateTime, delta_mins: i32) -> UtcDateTime {
    let total_mins = (dt.hour as i32) * 60 + (dt.minute as i32) + delta_mins;
    let mut day_shift = total_mins.div_euclid(1440);
    let new_total = total_mins.rem_euclid(1440);
    dt.hour = (new_total / 60) as u32;
    dt.minute = (new_total % 60) as u32;

    while day_shift > 0 {
        dt.day += 1;
        if dt.day > days_in_month(dt.year, dt.month) {
            dt.day = 1;
            dt.month += 1;
            if dt.month > 12 {
                dt.month = 1;
                dt.year += 1;
            }
        }
        day_shift -= 1;
    }
    while day_shift < 0 {
        if dt.day > 1 {
            dt.day -= 1;
        } else {
            if dt.month == 1 {
                dt.month = 12;
                dt.year = dt.year.saturating_sub(1);
            } else {
                dt.month -= 1;
            }
            dt.day = days_in_month(dt.year, dt.month);
        }
        day_shift += 1;
    }
    dt
}

fn parse_iso_to_utc(reset_iso: &str) -> Option<UtcDateTime> {
    let trimmed = reset_iso.trim();
    if !trimmed.is_ascii() {
        return None;
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() < 17
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || !matches!(bytes[10], b'T' | b't')
        || bytes[13] != b':'
    {
        return None;
    }

    let year: u32 = trimmed.get(0..4)?.parse().ok()?;
    let month: u32 = trimmed.get(5..7)?.parse().ok()?;
    let day: u32 = trimmed.get(8..10)?.parse().ok()?;
    let hour: u32 = trimmed.get(11..13)?.parse().ok()?;
    let minute: u32 = trimmed.get(14..16)?.parse().ok()?;

    let max_day = days_in_month(year, month);
    if max_day == 0 || day == 0 || day > max_day || hour >= 24 || minute >= 60 {
        return None;
    }

    let mut second: u32 = 0;
    let mut rest = trimmed.get(16..)?;
    if let Some(after_colon) = rest.strip_prefix(':') {
        let sec_str = after_colon.get(0..2)?;
        let sec: u32 = sec_str.parse().ok()?;
        if sec > 60 {
            return None;
        }
        second = sec.min(59);
        rest = after_colon.get(2..)?;
        if let Some(after_dot) = rest.strip_prefix('.') {
            let frac_len = after_dot.bytes().take_while(|b| b.is_ascii_digit()).count();
            if frac_len == 0 {
                return None;
            }
            rest = after_dot.get(frac_len..)?;
        }
    }

    let offset_mins = parse_tz_offset_minutes(rest)?;
    Some(shift_minutes(
        UtcDateTime {
            year,
            month,
            day,
            hour,
            minute,
            second,
        },
        -offset_mins,
    ))
}

/// ISO8601 日時文字列（UTC や `+HH:MM` / `-HH:MM` 等）を OS のローカルタイムゾーンの短い表記に変換する。
/// UNIX エポック（1970年以前）などの未設定センチネル値は `None` を返す。
pub fn format_reset_local_short(reset_iso: &str) -> Option<String> {
    let utc = parse_iso_to_utc(reset_iso)?;
    if utc.year <= 1970 {
        return None;
    }
    let utc_st = crate::gui::ffi::SYSTEMTIME {
        wYear: u16::try_from(utc.year).ok()?,
        wMonth: utc.month as u16,
        wDayOfWeek: 0,
        wDay: utc.day as u16,
        wHour: utc.hour as u16,
        wMinute: utc.minute as u16,
        wSecond: utc.second as u16,
        wMilliseconds: 0,
    };
    let mut local_st = crate::gui::ffi::SYSTEMTIME::default();
    let ok = unsafe {
        crate::gui::ffi::SystemTimeToTzSpecificLocalTime(
            std::ptr::null(),
            &raw const utc_st,
            &raw mut local_st,
        )
    };
    if ok == 0 {
        return None;
    }
    Some(format!(
        "{:02}/{:02} {:02}:{:02}リセット",
        local_st.wMonth, local_st.wDay, local_st.wHour, local_st.wMinute
    ))
}

/// ISO8601 日時文字列（UTC や `+HH:MM` / `-HH:MM` 等）を日本標準時（UTC+9）の短い表記に変換する。
/// UNIX エポック（1970年以前）などの未設定センチネル値は `None` を返す。
pub fn format_reset_jst_short(reset_iso: &str) -> Option<String> {
    let utc = parse_iso_to_utc(reset_iso)?;
    if utc.year <= 1970 {
        return None;
    }
    let jst = shift_minutes(utc, 9 * 60);
    Some(format!(
        "{:02}/{:02} {:02}:{:02}リセット",
        jst.month, jst.day, jst.hour, jst.minute
    ))
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let is_leap =
                (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
            if is_leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_multibyte_tz_offset_without_panic() {
        assert_eq!(parse_tz_offset_minutes("+あa"), None);
        assert_eq!(parse_tz_offset_minutes("-あ:a"), None);
        assert_eq!(parse_iso_to_utc("2026-04-12T10:00:00+あa"), None);
        assert_eq!(format_reset_jst_short("2026-04-12T10:00:00+あa"), None);
        assert_eq!(parse_tz_offset_minutes("+09:00"), Some(540));
        assert_eq!(parse_tz_offset_minutes("-0530"), Some(-330));
        assert_eq!(parse_tz_offset_minutes("Z"), Some(0));
    }
}
