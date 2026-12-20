//! Russian number, size and time formatting (prototype `utils/format.ts`).
//!
//! Pure functions, so the copy in the play table and the sample catalog stays
//! testable and identical to the design.

/// Narrow no-break space used as the thousands separator.
pub const THIN: char = '\u{202f}';

/// Group digits with a narrow no-break space: `48 211`.
#[must_use]
pub fn ru(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 * 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(THIN);
        }
        out.push(ch);
    }
    out
}

/// Decimal with a comma and fixed digits: `21,5`.
#[must_use]
pub fn dec(value: f64, digits: usize) -> String {
    format!("{value:.digits$}").replace('.', ",")
}

/// Size in МБ below 1 ГБ, otherwise ГБ with one decimal.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Rounded, non-negative sizes.
pub fn size(mb: f64) -> String {
    if mb >= 1024.0 {
        format!("{} ГБ", dec(mb / 1024.0, 1))
    } else {
        format!("{} МБ", ru(mb.max(0.0).round() as u64))
    }
}

/// Duration as a human estimate, never a clock: «≈ 12 мин», «меньше минуты».
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Rounded, non-negative.
pub fn eta(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "—".to_owned();
    }
    if seconds < 60.0 {
        return "меньше минуты".to_owned();
    }
    let minutes = (seconds / 60.0).round() as u64;
    if minutes < 60 {
        return format!("≈ {minutes} мин");
    }
    format!("≈ {} ч {:02} мин", minutes / 60, minutes % 60)
}

/// Russian plural form: `plural(4, ["игрок", "игрока", "игроков"])`.
#[must_use]
pub fn plural(n: u64, forms: [&'static str; 3]) -> &'static str {
    let a = n % 100;
    let b = a % 10;
    if a > 10 && a < 20 {
        forms[2]
    } else if b > 1 && b < 5 {
        forms[1]
    } else if b == 1 {
        forms[0]
    } else {
        forms[2]
    }
}

/// Free disk space in ГБ or ТБ (folder picker).
#[must_use]
pub fn free_space(gb: u64) -> String {
    if gb >= 1000 {
        #[allow(clippy::cast_precision_loss)] // Disk sizes are far below 2^52.
        let tb = gb as f64 / 1000.0;
        format!("{} ТБ", dec(tb, 2))
    } else {
        format!("{gb} ГБ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_digits_with_narrow_spaces() {
        assert_eq!(ru(0), "0");
        assert_eq!(ru(999), "999");
        assert_eq!(ru(48_211), "48\u{202f}211");
        assert_eq!(ru(1_234_567), "1\u{202f}234\u{202f}567");
    }

    #[test]
    fn formats_sizes_like_the_design() {
        assert_eq!(size(642.0), "642 МБ");
        assert_eq!(size(41_472.0), "40,5 ГБ");
        assert_eq!(size(1905.0), "1,9 ГБ");
        assert_eq!(size(-3.0), "0 МБ");
    }

    #[test]
    fn estimates_durations() {
        assert_eq!(eta(30.0), "меньше минуты");
        assert_eq!(eta(12.0 * 60.0), "≈ 12 мин");
        assert_eq!(eta(65.0 * 60.0), "≈ 1 ч 05 мин");
        assert_eq!(eta(f64::NAN), "—");
        assert_eq!(eta(-1.0), "—");
    }

    #[test]
    fn picks_russian_plural_forms() {
        let forms = ["игрок", "игрока", "игроков"];
        assert_eq!(plural(1, forms), "игрок");
        assert_eq!(plural(4, forms), "игрока");
        assert_eq!(plural(11, forms), "игроков");
        assert_eq!(plural(4666, forms), "игроков");
        assert_eq!(plural(21, forms), "игрок");
    }

    #[test]
    fn formats_decimals_and_free_space() {
        assert_eq!(dec(21.5, 1), "21,5");
        assert_eq!(free_space(412), "412 ГБ");
        assert_eq!(free_space(1240), "1,24 ТБ");
    }
}
