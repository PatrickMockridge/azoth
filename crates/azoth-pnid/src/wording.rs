//! The tool's own words, in Chinese or English.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/wording.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! Only the title-block captions, the revision table and the note prefix are
//! carried. A tag, a title or a note somebody typed is the drawing's content
//! and is never translated.

/// The two languages OpenPnID writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    /// `wording.lang_of`: anything beginning with "en" is English; the rest
    /// is the default, Chinese.
    #[must_use]
    pub fn of(value: Option<&str>) -> Self {
        match value {
            Some(text) if text.trim().to_lowercase().starts_with("en") => Self::En,
            _ => Self::Zh,
        }
    }
}

/// `wording.EN`, limited to the words this crate prints.
fn english(text: &str) -> Option<&'static str> {
    Some(match text {
        "设计" => "Design",
        "校核" => "Check",
        "审核" => "Review",
        "批准" => "Approve",
        "版次" => "Rev",
        "日期" => "Date",
        "比例" => "Scale",
        "张次" => "Sheet",
        "装置/单元" => "Plant",
        "图名" => "Title",
        "项目" => "Project",
        "项目号" => "Project no.",
        "图号" => "Drawing no.",
        "业主" => "Owner",
        "说明" => "Description",
        "签字" => "By",
        "管道及仪表流程图" => "Piping and instrumentation diagram",
        _ => return None,
    })
}

/// `wording.say`: one of the tool's own words.
#[must_use]
pub fn say(text: &str, lang: Lang) -> String {
    if lang == Lang::En {
        english(text).map_or_else(|| text.to_string(), str::to_string)
    } else {
        text.to_string()
    }
}

/// `wording.caption`: both languages on a Chinese sheet, English alone on an
/// English one.
#[must_use]
pub fn caption(zh: &str, lang: Lang) -> String {
    match lang {
        Lang::Zh => format!("{zh} {}", english(zh).unwrap_or(zh)),
        Lang::En => english(zh).unwrap_or(zh).to_string(),
    }
}

/// `wording.note_prefix`: `注1：` or `Note 1: `.
#[must_use]
pub fn note_prefix(number: &str, lang: Lang) -> String {
    match lang {
        Lang::En => format!("Note {number}: "),
        Lang::Zh => format!("注{number}："),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_caption_carries_both_languages_on_a_chinese_sheet() {
        assert_eq!(caption("图名", Lang::Zh), "图名 Title");
        assert_eq!(caption("图名", Lang::En), "Title");
        assert_eq!(note_prefix("1", Lang::Zh), "注1：");
        assert_eq!(note_prefix("1", Lang::En), "Note 1: ");
    }

    #[test]
    fn a_tag_is_never_translated() {
        assert_eq!(say("P-101", Lang::En), "P-101");
        assert_eq!(
            say("管道及仪表流程图", Lang::En),
            "Piping and instrumentation diagram"
        );
    }
}
