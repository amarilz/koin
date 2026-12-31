pub fn parse_cents(text: &str) -> Option<i64> {
    let (sign, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    let whole_and_fraction = unsigned.split_once([',', '.']);
    let (whole, fraction) = whole_and_fraction.unwrap_or((unsigned, "00"));
    if whole.is_empty()
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !matches!(fraction.len(), 1 | 2)
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let units = i128::from(whole.parse::<u64>().ok()?);
    let fraction_cents =
        i128::from(fraction.parse::<u8>().ok()?) * if fraction.len() == 1 { 10 } else { 1 };
    i64::try_from(sign * (units * 100 + fraction_cents)).ok()
}
