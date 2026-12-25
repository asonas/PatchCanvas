use crate::catalogue::{ParamKind, ParamSpec};
use std::{fmt, io};

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub en: String,
    pub ja: String,
}

impl Message {
    pub fn new(en: impl Into<String>, ja: impl Into<String>) -> Self {
        Self {
            en: en.into(),
            ja: ja.into(),
        }
    }

    pub fn get(&self, language: &str) -> &str {
        if language.starts_with("ja") {
            &self.ja
        } else {
            &self.en
        }
    }

    pub fn prefix(self, en: impl AsRef<str>, ja: impl AsRef<str>) -> Self {
        Self::new(
            format!("{}{}", en.as_ref(), self.en),
            format!("{}{}", ja.as_ref(), self.ja),
        )
    }

    pub(crate) fn toml(reason: &str) -> Self {
        let reason = reason.replace(['\n', '\r'], " ");
        Self::new(
            format!("invalid TOML: {reason}"),
            format!("TOML として読めません（{reason}）"),
        )
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.en)
    }
}

impl std::error::Error for Message {}

impl From<io::Error> for Message {
    fn from(error: io::Error) -> Self {
        let en = error.to_string();
        let ja = match error.kind() {
            io::ErrorKind::NotFound => "ファイルが見つかりません".into(),
            io::ErrorKind::PermissionDenied => "ファイルへのアクセス権がありません".into(),
            io::ErrorKind::IsADirectory => "ファイルではなくフォルダが指定されています".into(),
            io::ErrorKind::ReadOnlyFilesystem => "読み取り専用のファイルです".into(),
            io::ErrorKind::StorageFull => "保存先の空き容量がありません".into(),
            _ => format!("ファイルを処理できません（{en}）"),
        };
        Self::new(en, ja)
    }
}

pub(crate) fn parse_value(spec: &ParamSpec, raw: &str, label: &str) -> Result<f32, Message> {
    let parsed = match spec.kind {
        ParamKind::Choice(choices) => choices.iter().position(|c| *c == raw).map(|i| i as f32),
        ParamKind::Number { .. } => spec.parse(raw),
    };
    parsed.ok_or_else(|| value_error(spec, raw, label))
}

pub(crate) fn value_error(spec: &ParamSpec, raw: &str, label: &str) -> Message {
    match spec.kind {
        ParamKind::Choice(_) => {
            let range = value_range(spec);
            Message::new(
                format!("{label}: {raw:?} is not a choice ({})", range.en),
                format!("{label}: {raw:?} は選べません（{}）", range.ja),
            )
        }
        ParamKind::Number { unit, .. } => {
            let range = value_range(spec);
            let en_range = range.en;
            let ja_range = range.ja;
            let mut number = raw.trim();
            if unit == "s" && number.ends_with("ms") {
                number = number.trim_end_matches("ms").trim();
            } else if !unit.is_empty() {
                number = number.strip_suffix(unit).unwrap_or(number).trim();
            }
            number = number.strip_suffix('k').unwrap_or(number).trim();
            if number.parse::<f32>().is_ok() {
                Message::new(
                    format!(
                        "{label}: {} is out of range ({})",
                        raw.trim(),
                        en_range.trim()
                    ),
                    format!(
                        "{label}: {} は範囲外です（{}）",
                        raw.trim(),
                        ja_range.trim()
                    ),
                )
            } else {
                Message::new(
                    format!("{label}: {raw:?} is not a number ({})", en_range.trim()),
                    format!(
                        "{label}: {raw:?} を数として読めません（{}）",
                        ja_range.trim()
                    ),
                )
            }
        }
    }
}

pub(crate) fn value_range(spec: &ParamSpec) -> Message {
    match spec.kind {
        ParamKind::Number { min, max, unit, .. } => Message::new(
            format!("{min}..{max} {unit}").trim(),
            format!("{min}〜{max} {unit}").trim(),
        ),
        ParamKind::Choice(c) => Message::new(c.join(", "), c.join("、")),
    }
}
