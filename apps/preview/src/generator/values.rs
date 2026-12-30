//! The current manifest determines which fields can leave the form. An
//! inspection can replace a schema while an old draft is still available.
use super::wire::GeneratorField;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn default_field_value(field: &GeneratorField) -> Option<Value> {
    if let Some(v) = &field.default_text {
        return Some(Value::String(v.clone()));
    }
    if let Some(v) = field.default_number {
        return Some(Value::from(v));
    }
    if let Some(v) = field.default_toggle {
        return Some(Value::Bool(v));
    }
    if field.kind == "toggle" && field.required == Some(true) {
        return Some(Value::Bool(false));
    }
    if field.kind == "select" {
        if let Some(first) = field.options.as_ref().and_then(|o| o.first()) {
            return Some(Value::String(first.clone()));
        }
    }
    None
}

type Values = BTreeMap<String, Value>;
pub(super) fn submission(
    fields: &[GeneratorField],
    draft: Option<&Values>,
) -> Result<Values, String> {
    let mut out = Values::new();
    for field in fields {
        let value = draft
            .and_then(|d| d.get(&field.id))
            .cloned()
            .or_else(|| default_field_value(field));
        let label = &field.label;
        if field.required == Some(true)
            && value
                .as_ref()
                .is_none_or(|v| v.as_str().is_some_and(|s| s.trim().is_empty()))
        {
            return Err(format!("{label} is required."));
        }
        let Some(value) = value else {
            continue;
        };
        match field.kind.as_str() {
            "number" => {
                let Some(n) = value.as_f64() else {
                    return Err(format!("Enter a number for {label}."));
                };
                if let Some(min) = field.min.filter(|m| n < *m) {
                    return Err(format!("{label} must be at least {min}."));
                }
                if let Some(max) = field.max.filter(|m| n > *m) {
                    return Err(format!("{label} must be at most {max}."));
                }
            }
            "select"
                if !value.as_str().is_some_and(|s| {
                    field
                        .options
                        .as_ref()
                        .is_some_and(|o| o.iter().any(|k| k == s))
                }) =>
            {
                return Err(format!("Choose an available option for {label}."))
            }
            "toggle" if !value.is_boolean() => return Err(format!("Set {label} to On or Off.")),
            "text" | "textarea" if !value.is_string() => {
                return Err(format!("Enter text for {label}."))
            }
            _ => {}
        }
        out.insert(field.id.clone(), value);
    }
    Ok(out)
}

#[cfg(test)]
#[path = "../../tests/unit/generator/values.rs"]
mod tests;
