pub fn number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    if value.abs() < 0.0001 || value.abs() >= 1e8 {
        return format!("{value:.4e}");
    }
    format!("{value:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}
