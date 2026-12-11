//! Deterministic TypeScript identifier and file-slug generation (never emits entity UUIDs).

use std::collections::HashSet;

const RESERVED_TS: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "async",
    "await",
    "type",
    "interface",
    "implements",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "project",
    "mix",
    "channels",
    "samples",
    "patterns",
    "tracks",
    "automation",
];

/// Allocates unique, human-readable camelCase TypeScript identifiers within a scope.
#[derive(Debug, Default)]
pub struct IdentifierScope {
    used: HashSet<String>,
}

impl IdentifierScope {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc(&mut self, raw: &str, fallback_prefix: &str) -> String {
        let base = to_camel_ident(raw, fallback_prefix);
        if self.used.insert(base.clone()) {
            return base;
        }
        let mut suffix = 2usize;
        loop {
            let candidate = format!("{base}{suffix}");
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
            suffix += 1;
        }
    }
}

/// Convert an arbitrary label into a safe camelCase TypeScript identifier.
pub fn to_camel_ident(raw: &str, fallback_prefix: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            current.push(ch.to_ascii_lowercase());
        } else if !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        words.push(current);
    }

    let mut out = String::new();
    for (idx, word) in words.iter().enumerate() {
        if idx == 0 {
            out.push_str(word);
        } else {
            let mut chars = word.chars();
            if let Some(first) = chars.next() {
                out.push(first.to_ascii_uppercase());
                out.push_str(chars.as_str());
            }
        }
    }

    if out.is_empty() {
        out.push_str(fallback_prefix);
    } else if out.as_bytes()[0].is_ascii_digit() {
        out = format!("{fallback_prefix}{}", capitalize_first(&out));
    }

    if RESERVED_TS.contains(&out.as_str()) {
        out.push_str("Item");
    }
    out
}

/// Convert an arbitrary label into a safe lowercase kebab-case filename slug.
pub fn to_file_slug(raw: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !out.is_empty() && !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

/// Escape a Rust string as a JSON/TS double-quoted string literal.
pub fn ts_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_string())
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

#[cfg(test)]
#[path = "../../tests/unit/identifiers.rs"]
mod tests;
