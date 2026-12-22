use std::collections::BTreeMap;

use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq)]
pub enum SandboxValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    String(String),
    Raw(String),
}

impl SandboxValue {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Bool(b) => Value::Bool(*b),
            Self::Int(i) => Value::Number((*i).into()),
            Self::Float(f) => serde_json::Number::from_f64(*f)
                .map(Value::Number)
                .unwrap_or_else(|| Value::String(f.to_string())),
            Self::String(s) | Self::Raw(s) => Value::String(s.clone()),
        }
    }

    pub fn render(&self) -> String {
        match self {
            Self::Bool(b) => b.to_string(),
            Self::Int(i) => i.to_string(),
            Self::Float(f) => {
                if f.fract() == 0.0 {
                    format!("{f:.1}")
                } else {
                    f.to_string()
                }
            }
            Self::String(s) => format!("\"{}\"", escape_lua(s)),
            Self::Raw(s) => s.clone(),
        }
    }

    fn parse(raw: &str) -> Self {
        let raw = raw.trim();
        if raw.eq_ignore_ascii_case("true") {
            return Self::Bool(true);
        }
        if raw.eq_ignore_ascii_case("false") {
            return Self::Bool(false);
        }
        if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
            return Self::String(unescape_lua(&raw[1..raw.len() - 1]));
        }
        if let Ok(i) = raw.parse::<i64>() {
            return Self::Int(i);
        }
        if let Ok(f) = raw.parse::<f64>() {
            if f.is_finite() {
                return Self::Float(f);
            }
        }
        Self::Raw(raw.to_string())
    }
}

#[derive(Debug, Clone, PartialEq)]
enum SandboxLine {
    Blank,
    Comment(String),
    Header(String),
    Footer(String),
    Key(SandboxKey),
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
struct SandboxKey {
    key: String,
    value: SandboxValue,
    raw: String,
    indent: String,
    comma: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SandboxDocument {
    lines: Vec<SandboxLine>,
    crlf: bool,
}

impl SandboxDocument {
    pub fn parse(raw: &str) -> Self {
        let crlf = raw.contains("\r\n");
        let mut lines = Vec::new();
        let mut depth = 0usize;
        for line in raw.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let trimmed = line.trim();
            if depth > 0 {
                if trimmed.starts_with('}') {
                    depth = depth.saturating_sub(1);
                } else if trimmed.ends_with('{') {
                    depth += 1;
                }
                lines.push(SandboxLine::Other(line.to_string()));
                continue;
            }
            if trimmed.is_empty() {
                lines.push(SandboxLine::Blank);
                continue;
            }
            if trimmed.starts_with("--") {
                lines.push(SandboxLine::Comment(line.to_string()));
                continue;
            }
            if trimmed.starts_with("SandboxVars") && trimmed.ends_with('{') {
                lines.push(SandboxLine::Header(line.to_string()));
                continue;
            }
            if trimmed.starts_with('}') {
                lines.push(SandboxLine::Footer(line.to_string()));
                continue;
            }
            let Some((key, rhs)) = trimmed.split_once('=') else {
                lines.push(SandboxLine::Other(line.to_string()));
                continue;
            };
            let key = key.trim();
            if key.is_empty() || key.contains(' ') || key.contains('\t') {
                lines.push(SandboxLine::Other(line.to_string()));
                continue;
            }
            let mut rhs = rhs.trim();
            let mut comma = false;
            if let Some(stripped) = rhs.strip_suffix(',') {
                rhs = stripped.trim_end();
                comma = true;
            }
            // Nested tables span lines; preserve them verbatim rather than
            // corrupting the file.
            if rhs.starts_with('{') && !rhs.ends_with('}') {
                depth += 1;
                lines.push(SandboxLine::Other(line.to_string()));
                continue;
            }
            if rhs.starts_with('{') && rhs.ends_with('}') {
                lines.push(SandboxLine::Other(line.to_string()));
                continue;
            }
            let indent = line[..line.len() - line.trim_start().len()].to_string();
            lines.push(SandboxLine::Key(SandboxKey {
                key: key.to_string(),
                value: SandboxValue::parse(rhs),
                raw: line.to_string(),
                indent,
                comma,
            }));
        }
        if raw.ends_with('\n') && lines.last() == Some(&SandboxLine::Blank) {
            lines.pop();
        }
        Self { lines, crlf }
    }

    pub fn values(&self) -> BTreeMap<String, Value> {
        let mut map = BTreeMap::new();
        for line in &self.lines {
            if let SandboxLine::Key(entry) = line {
                map.entry(entry.key.clone())
                    .or_insert_with(|| entry.value.to_json());
            }
        }
        map
    }

    pub fn get(&self, key: &str) -> Option<&SandboxValue> {
        self.lines.iter().find_map(|line| match line {
            SandboxLine::Key(entry) if entry.key == key => Some(&entry.value),
            _ => None,
        })
    }

    pub fn set(&mut self, key: &str, value: &Value) {
        for line in &mut self.lines {
            if let SandboxLine::Key(entry) = line {
                if entry.key == key {
                    // Preserve the existing Lua type when a client sends a
                    // number/boolean as a JSON string.
                    entry.value = match (&entry.value, value) {
                        (SandboxValue::Int(_), Value::String(s)) => s
                            .parse::<i64>()
                            .map(SandboxValue::Int)
                            .unwrap_or_else(|_| SandboxValue::String(s.clone())),
                        (SandboxValue::Float(_), Value::String(s)) => s
                            .parse::<f64>()
                            .map(SandboxValue::Float)
                            .unwrap_or_else(|_| SandboxValue::String(s.clone())),
                        (SandboxValue::Bool(_), Value::String(s))
                            if s.eq_ignore_ascii_case("true")
                                || s.eq_ignore_ascii_case("false") =>
                        {
                            SandboxValue::Bool(s.eq_ignore_ascii_case("true"))
                        }
                        _ => json_to_sandbox(value),
                    };
                    entry.raw = format!(
                        "{}{} = {}{}",
                        entry.indent,
                        entry.key,
                        entry.value.render(),
                        if entry.comma { "," } else { "" }
                    );
                    return;
                }
            }
        }
        let new = SandboxKey {
            key: key.to_string(),
            value: json_to_sandbox(value),
            raw: format!("    {key} = {},", json_to_sandbox(value).render()),
            indent: "    ".to_string(),
            comma: true,
        };
        let footer = self
            .lines
            .iter()
            .rposition(|line| matches!(line, SandboxLine::Footer(_)));
        match footer {
            Some(idx) => self.lines.insert(idx, SandboxLine::Key(new)),
            None => self.lines.push(SandboxLine::Key(new)),
        }
    }

    pub fn apply_map(&mut self, map: &Map<String, Value>) {
        for (key, value) in map {
            self.set(key, value);
        }
    }

    pub fn render(&self) -> String {
        let eol = if self.crlf { "\r\n" } else { "\n" };
        let mut out = String::new();
        for line in &self.lines {
            let rendered = match line {
                SandboxLine::Blank => String::new(),
                SandboxLine::Comment(text)
                | SandboxLine::Header(text)
                | SandboxLine::Footer(text)
                | SandboxLine::Other(text) => text.clone(),
                SandboxLine::Key(entry) => entry.raw.clone(),
            };
            out.push_str(&rendered);
            out.push_str(eol);
        }
        out
    }

    pub fn raw(&self) -> String {
        self.render()
    }

    pub fn has_sandbox_table(&self) -> bool {
        self.lines
            .iter()
            .any(|line| matches!(line, SandboxLine::Header(_)))
            && self
                .lines
                .iter()
                .any(|line| matches!(line, SandboxLine::Footer(_)))
    }
}

fn json_to_sandbox(value: &Value) -> SandboxValue {
    match value {
        Value::Bool(b) => SandboxValue::Bool(*b),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                SandboxValue::Int(i)
            } else {
                SandboxValue::Float(n.as_f64().unwrap_or(0.0))
            }
        }
        Value::String(s) => SandboxValue::String(s.clone()),
        Value::Null => SandboxValue::Raw(String::new()),
        Value::Array(items) => SandboxValue::Raw(
            items
                .iter()
                .map(|v| match v {
                    Value::String(s) => format!("\"{}\"", escape_lua(s)),
                    _ => v.to_string(),
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Value::Object(_) => SandboxValue::Raw(String::new()),
    }
}

fn escape_lua(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "")
}

fn unescape_lua(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "-- Spiffo sandbox\n\
SandboxVars = {\n\
    Version = 4,\n\
    Zombies = 4,\n\
    -- friendly comment\n\
    PVP = false,\n\
    Seed = \"Knox County\",\n\
    Speed = 1.5,\n\
    OldKey = 12,\n\
}\n";

    #[test]
    fn parses_types_and_comments() {
        let doc = SandboxDocument::parse(SAMPLE);
        assert_eq!(doc.get("Zombies"), Some(&SandboxValue::Int(4)));
        assert_eq!(doc.get("PVP"), Some(&SandboxValue::Bool(false)));
        assert_eq!(
            doc.get("Seed"),
            Some(&SandboxValue::String("Knox County".to_string()))
        );
        assert_eq!(doc.get("Speed"), Some(&SandboxValue::Float(1.5)));
        let values = doc.values();
        assert_eq!(values.get("Version"), Some(&Value::Number(4.into())));
        assert_eq!(values.get("PVP"), Some(&Value::Bool(false)));
    }

    #[test]
    fn writes_values_and_preserves_comments() {
        let mut doc = SandboxDocument::parse(SAMPLE);
        doc.set("Zombies", &Value::Number(2.into()));
        doc.set("PVP", &Value::Bool(true));
        doc.set("Seed", &Value::String("Muldraugh".to_string()));
        doc.set("NewKey", &Value::Bool(false));
        let out = doc.raw();
        assert!(out.contains("-- friendly comment"));
        assert!(out.contains("Zombies = 2,"));
        assert!(out.contains("PVP = true,"));
        assert!(out.contains("Seed = \"Muldraugh\","));
        assert!(out.contains("OldKey = 12,"));
        assert!(out.contains("    NewKey = false,"));
        let reparsed = SandboxDocument::parse(&out);
        assert_eq!(reparsed.get("Zombies"), Some(&SandboxValue::Int(2)));
        assert!(out.trim_end().ends_with('}'));
    }

    #[test]
    fn quoted_escapes_roundtrip() {
        let mut doc = SandboxDocument::parse(SAMPLE);
        doc.set("Seed", &Value::String("a \"quoted\" \\ value".to_string()));
        let out = doc.raw();
        let reparsed = SandboxDocument::parse(&out);
        assert_eq!(
            reparsed.get("Seed"),
            Some(&SandboxValue::String("a \"quoted\" \\ value".to_string()))
        );
    }

    #[test]
    fn preserves_unknown_nested_lines() {
        let sample = "SandboxVars = {\n    Nested = {\n        A = 1,\n    },\n}\n";
        let mut doc = SandboxDocument::parse(sample);
        doc.set("A", &Value::Number(2.into()));
        let out = doc.raw();
        // Nested lines are preserved verbatim; a duplicate flat A is appended.
        assert!(out.contains("        A = 1,"));
    }
}
