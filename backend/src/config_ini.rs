use std::collections::BTreeMap;

use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq)]
enum IniLine {
    Blank,
    Comment(String),
    Section(String),
    Key { key: String, value: String },
    Other(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct IniDocument {
    lines: Vec<IniLine>,
    crlf: bool,
}

impl IniDocument {
    pub fn parse(raw: &str) -> Self {
        let crlf = raw.contains("\r\n");
        let mut lines = Vec::new();
        for line in raw.split('\n') {
            let line = line.strip_suffix('\r').unwrap_or(line);
            let trimmed = line.trim();
            if trimmed.is_empty() {
                lines.push(IniLine::Blank);
            } else if trimmed.starts_with('#') || trimmed.starts_with(';') {
                lines.push(IniLine::Comment(line.to_string()));
            } else if trimmed.starts_with('[') && trimmed.ends_with(']') {
                lines.push(IniLine::Section(trimmed.to_string()));
            } else if let Some((key, value)) = trimmed.split_once('=') {
                let key = key.trim();
                if key.is_empty() {
                    lines.push(IniLine::Other(line.to_string()));
                } else {
                    lines.push(IniLine::Key {
                        key: key.to_string(),
                        value: value.trim().to_string(),
                    });
                }
            } else {
                lines.push(IniLine::Other(line.to_string()));
            }
        }
        // A trailing newline produces a final empty piece; drop it and remember
        // by always emitting a newline in render().
        if raw.ends_with('\n') && lines.last() == Some(&IniLine::Blank) {
            lines.pop();
        }
        Self { lines, crlf }
    }

    pub fn values(&self) -> BTreeMap<String, Value> {
        let mut map = BTreeMap::new();
        for line in &self.lines {
            if let IniLine::Key { key, value } = line {
                map.entry(key.clone()).or_insert_with(|| typed_value(value));
            }
        }
        map
    }

    pub fn string_values(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for line in &self.lines {
            if let IniLine::Key { key, value } = line {
                map.entry(key.clone()).or_insert_with(|| value.clone());
            }
        }
        map
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find_map(|line| match line {
            IniLine::Key {
                key: existing,
                value,
            } if existing.eq_ignore_ascii_case(key) => Some(value.as_str()),
            _ => None,
        })
    }

    pub fn set(&mut self, key: &str, value: &str) {
        for line in &mut self.lines {
            if let IniLine::Key {
                key: existing,
                value: current,
            } = line
            {
                if existing.eq_ignore_ascii_case(key) {
                    *current = value.to_string();
                    return;
                }
            }
        }
        self.lines.push(IniLine::Key {
            key: key.to_string(),
            value: value.to_string(),
        });
    }

    pub fn apply_map(&mut self, map: &Map<String, Value>) {
        for (key, value) in map {
            self.set(key, &format_value(value));
        }
    }

    pub fn render(&self) -> String {
        let eol = if self.crlf { "\r\n" } else { "\n" };
        let mut out = String::new();
        for line in &self.lines {
            let rendered = match line {
                IniLine::Blank => String::new(),
                IniLine::Comment(text) => text.clone(),
                IniLine::Section(text) => text.clone(),
                IniLine::Key { key, value } => format!("{key}={value}"),
                IniLine::Other(text) => text.clone(),
            };
            out.push_str(&rendered);
            out.push_str(eol);
        }
        out
    }

    pub fn raw(&self) -> String {
        self.render()
    }
}

pub fn typed_value(raw: &str) -> Value {
    if raw.eq_ignore_ascii_case("true") {
        Value::Bool(true)
    } else if raw.eq_ignore_ascii_case("false") {
        Value::Bool(false)
    } else if let Ok(i) = raw.parse::<i64>() {
        Value::Number(i.into())
    } else if let Ok(f) = raw.parse::<f64>() {
        if f.is_finite() {
            serde_json::Number::from_f64(f)
                .map(Value::Number)
                .unwrap_or_else(|| Value::String(raw.to_string()))
        } else {
            Value::String(raw.to_string())
        }
    } else {
        Value::String(raw.to_string())
    }
}

pub fn format_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(items) => items.iter().map(format_value).collect::<Vec<_>>().join(";"),
        Value::Object(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "# Project Zomboid server config\n\
Public=true\n\
PublicName=My server\n\
Port=16261\n\
MaxPlayers=32\n\
\n\
# unknown keys survive\n\
CustomKey=hello\n\
Mods=ModA;ModB\n";

    #[test]
    fn parses_preserves_and_types() {
        let doc = IniDocument::parse(SAMPLE);
        assert_eq!(doc.get("Public"), Some("true"));
        assert_eq!(doc.get("PublicName"), Some("My server"));
        let values = doc.values();
        assert_eq!(values.get("Public"), Some(&Value::Bool(true)));
        assert_eq!(values.get("Port"), Some(&Value::Number(16261.into())));
        let raw = doc.raw();
        assert!(raw.contains("# unknown keys survive"));
        assert!(raw.contains("CustomKey=hello"));
    }

    #[test]
    fn edit_preserves_comments_and_order() {
        let mut doc = IniDocument::parse(SAMPLE);
        doc.set("MaxPlayers", "16");
        doc.set("NewKey", "new");
        let raw = doc.raw();
        let lines: Vec<&str> = raw.lines().collect();
        assert_eq!(lines[0], "# Project Zomboid server config");
        assert_eq!(lines[4], "MaxPlayers=16");
        assert!(raw.contains("CustomKey=hello"));
        assert!(raw.ends_with("NewKey=new\n"));
        // Unknown value is not re-typed behind our back.
        let reparsed = IniDocument::parse(&raw);
        assert_eq!(reparsed.get("Mods"), Some("ModA;ModB"));
    }

    #[test]
    fn preserves_crlf() {
        let doc = IniDocument::parse("Public=true\r\nPort=16261\r\n");
        assert!(doc.raw().contains("Public=true\r\n"));
    }

    #[test]
    fn apply_map_formats_values() {
        let mut doc = IniDocument::parse(SAMPLE);
        let map: Map<String, Value> =
            serde_json::from_str(r#"{"Public":false,"Port":16262,"Mods":["A","B"]}"#).unwrap();
        doc.apply_map(&map);
        assert_eq!(doc.get("Public"), Some("false"));
        assert_eq!(doc.get("Port"), Some("16262"));
        assert_eq!(doc.get("Mods"), Some("A;B"));
    }
}
