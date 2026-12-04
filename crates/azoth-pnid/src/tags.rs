//! The next tag for an object placed without one.
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//! Ported from `openpnid/tags.py` at OpenPnID commit
//! `4dd152a4121948a25197cc0f0e1e157e7e2232b6`.
//!
//! The sheet's own habit wins: if it already numbers its pumps P-101 and
//! P-102, the next pump is P-103. Only a sheet with nothing of that family
//! falls back to the family's default letters, captured from OpenPnID's
//! `tags.family` in the symbol table. Equipment is numbered by family; a
//! valve or fitting only when the sheet already numbers that class.

use crate::model::PnidDocument;
use crate::symbol::{self, SymbolKind};

/// The first number a family uses.
pub const FIRST: u64 = 101;
/// The letter for a class whose family has no default.
pub const FALLBACK: &str = "X";

/// A tag split into its parts, the `tags.TAG` regex without the regex crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagParts {
    pub letters: String,
    pub sep: String,
    pub number: u64,
    pub suffix: String,
}

/// Split `P-101`, `XV-101` or `P101`; anything else is `None`.
#[must_use]
pub fn parse_tag(tag: &str) -> Option<TagParts> {
    let bytes = tag.as_bytes();
    let mut at = 0;
    while at < bytes.len() && bytes[at].is_ascii_uppercase() {
        at += 1;
    }
    if at == 0 {
        return None;
    }
    let letters = tag[..at].to_string();
    let sep = if bytes.get(at) == Some(&b'-') {
        at += 1;
        "-".to_string()
    } else {
        String::new()
    };
    let digits_at = at;
    while at < bytes.len() && bytes[at].is_ascii_digit() {
        at += 1;
    }
    if at == digits_at {
        return None;
    }
    let number = tag[digits_at..at].parse().ok()?;
    let suffix_at = at;
    while at < bytes.len() && bytes[at].is_ascii_uppercase() {
        at += 1;
    }
    if at != bytes.len() {
        return None;
    }
    Some(TagParts {
        letters,
        sep,
        number,
        suffix: tag[suffix_at..].to_string(),
    })
}

/// The letters family this item belongs to, for equipment.
fn item_letter(item: &crate::model::Item) -> Option<&'static str> {
    symbol::get(&item.dexpi_class).and_then(|spec| spec.tag_letter)
}

/// The next tag for a class, or `None` when a fitting's class is unnumbered.
#[must_use]
pub fn next_tag(document: &PnidDocument, dexpi_class: &str, actuated: bool) -> Option<String> {
    let spec = symbol::get(dexpi_class)?;
    let equipment = spec.kind == SymbolKind::Equipment;
    let alike: Vec<&crate::model::Item> = document
        .items
        .iter()
        .filter(|item| {
            if equipment {
                item.kind == SymbolKind::Equipment && item_letter(item) == spec.tag_letter
            } else {
                item.dexpi_class == dexpi_class
                    && document.actuations.iter().any(|act| act.valve == item.id) == actuated
            }
        })
        .collect();
    let numbered: Vec<TagParts> = alike
        .iter()
        .filter_map(|item| item.tag.as_deref().and_then(parse_tag))
        .collect();
    let (letters, sep) = if let Some(last) = numbered.last() {
        (last.letters.clone(), last.sep.clone())
    } else if equipment {
        (
            spec.tag_letter.unwrap_or(FALLBACK).to_string(),
            "-".to_string(),
        )
    } else {
        return None;
    };
    let used: Vec<u64> = document
        .items
        .iter()
        .filter_map(|item| item.tag.as_deref().and_then(parse_tag))
        .filter(|parts| parts.letters == letters && parts.sep == sep)
        .map(|parts| parts.number)
        .collect();
    let next = used
        .iter()
        .copied()
        .max()
        .map_or(FIRST, |number| number + 1);
    Some(format!("{letters}{sep}{next}"))
}

/// The object that already has this tag, if any (other than `but`).
#[must_use]
pub fn taken<'a>(document: &'a PnidDocument, tag: &str, but: Option<&str>) -> Option<&'a str> {
    let tag = tag.trim();
    if tag.is_empty() {
        return None;
    }
    document
        .items
        .iter()
        .find(|item| Some(item.id.as_str()) != but && item.tag.as_deref() == Some(tag))
        .map(|item| item.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> PnidDocument {
        let mut document = PnidDocument::blank();
        document
            .place("CentrifugalPump", 100.0, 150.0, Some("P-101"), 0.0)
            .unwrap();
        document
            .place("BallValve", 160.0, 150.0, Some("XV-101"), 0.0)
            .unwrap();
        document
            .place("Tank", 240.0, 150.0, Some("T-101"), 0.0)
            .unwrap();
        document
    }

    #[test]
    fn a_tag_is_letters_an_optional_separator_digits_and_a_suffix() {
        assert_eq!(
            parse_tag("P-101A"),
            Some(TagParts {
                letters: "P".to_string(),
                sep: "-".to_string(),
                number: 101,
                suffix: "A".to_string(),
            })
        );
        assert_eq!(parse_tag("XV101").map(|parts| parts.number), Some(101));
        assert_eq!(parse_tag("nope"), None);
        assert_eq!(parse_tag("P-"), None);
        assert_eq!(parse_tag("P-101-2"), None);
    }

    #[test]
    fn the_sheets_own_numbering_wins() {
        let document = sheet();
        assert_eq!(
            next_tag(&document, "BallValve", false).as_deref(),
            Some("XV-102")
        );
        assert_eq!(
            next_tag(&document, "CentrifugalPump", false).as_deref(),
            Some("P-102")
        );
        // The tank carries T-101, so its family continues at T-102 even
        // though the family's default letter is V.
        assert_eq!(next_tag(&document, "Tank", false).as_deref(), Some("T-102"));
    }

    #[test]
    fn an_equipment_family_with_no_number_uses_its_default_letter() {
        let document = PnidDocument::blank();
        assert_eq!(
            next_tag(&document, "CentrifugalPump", false).as_deref(),
            Some("P-101")
        );
    }

    #[test]
    fn a_fitting_is_not_numbered_unless_the_sheet_already_does() {
        let document = PnidDocument::blank();
        assert_eq!(next_tag(&document, "BallValve", false), None);
    }

    #[test]
    fn a_taken_tag_names_its_owner() {
        let document = sheet();
        assert_eq!(taken(&document, "P-101", None), Some("CentrifugalPump-1"));
        assert_eq!(taken(&document, "P-101", Some("CentrifugalPump-1")), None);
    }
}
