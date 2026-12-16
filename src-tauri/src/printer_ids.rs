//! A printer's id: derived once from its label when it is added, never changed afterwards.
//!
//! Callers print to a printer by id (`"printer": "kitchen"`), so an id that followed its label
//! would break every program that names it the day someone renames the printer.

use std::collections::HashSet;

/// The longest id the settings accept.
pub const MAX_ID_LEN: usize = 32;

/// The id for a printer labelled `label`, unused among `taken`: the label's Latin letters and
/// digits joined by `-`, else `printer-N`; a taken id gets `-2`, `-3`… within 32 characters.
pub fn derive_id(label: &str, taken: &HashSet<String>) -> String {
    let slug = slug(label);
    // A label with no Latin letter (Persian, or only digits) would give an id nobody can read
    // as a name; `printer-N` says what it is.
    if !slug.bytes().any(|b| b.is_ascii_lowercase()) {
        return (1..)
            .map(|n| with_suffix("printer", n))
            .find(|id| !taken.contains(id))
            .expect("a free number");
    }
    if !taken.contains(&slug) {
        return slug;
    }
    (2..)
        .map(|n| with_suffix(&slug, n))
        .find(|id| !taken.contains(id))
        .expect("a free suffix")
}

/// A label as it is stored: trimmed, with Arabic yeh and kaf written as their Persian letters,
/// so two labels a person reads as equal are equal.
pub fn normalize_label(label: &str) -> String {
    label
        .trim()
        .replace('\u{064A}', "\u{06CC}")
        .replace('\u{0643}', "\u{06A9}")
}

fn slug(label: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in label.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if gap && !out.is_empty() {
                out.push('-');
            }
            out.push(c);
            gap = false;
        } else {
            gap = true;
        }
    }
    cut(&out, MAX_ID_LEN)
}

/// `text` cut to `max` bytes without a trailing dash; `text` is ASCII.
fn cut(text: &str, max: usize) -> String {
    text[..text.len().min(max)]
        .trim_end_matches('-')
        .to_string()
}

fn with_suffix(base: &str, n: u32) -> String {
    let suffix = format!("-{n}");
    format!("{}{suffix}", cut(base, MAX_ID_LEN - suffix.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn taken(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    fn valid(id: &str) -> bool {
        (1..=32).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !id.starts_with('-')
            && !id.ends_with('-')
            && !id.contains("--")
    }

    #[test]
    fn a_latin_label_becomes_its_slug() {
        assert_eq!(derive_id("Counter 80 mm", &taken(&[])), "counter-80-mm");
        assert_eq!(derive_id("  Kitchen!! ", &taken(&[])), "kitchen");
    }

    #[test]
    fn a_label_with_no_latin_letter_becomes_printer_n() {
        assert_eq!(derive_id("چاپگر صندوق", &taken(&[])), "printer-1");
        assert_eq!(
            derive_id("چاپگر صندوق", &taken(&["printer-1"])),
            "printer-2"
        );
        assert_eq!(derive_id("چاپگر 2", &taken(&[])), "printer-1");
        assert_eq!(derive_id("!!!", &taken(&[])), "printer-1");
        assert_eq!(derive_id("", &taken(&[])), "printer-1");
    }

    #[test]
    fn a_taken_id_gets_the_next_free_suffix() {
        assert_eq!(derive_id("Kitchen", &taken(&["kitchen"])), "kitchen-2");
        assert_eq!(
            derive_id("Kitchen", &taken(&["kitchen", "kitchen-2"])),
            "kitchen-3"
        );
    }

    #[test]
    fn a_long_label_with_a_suffix_stays_within_32() {
        let label = "a".repeat(40);
        let first = derive_id(&label, &taken(&[]));
        assert_eq!(first.len(), 32);
        let second = derive_id(&label, &taken(&[&first]));
        assert!(second.len() <= 32 && second.ends_with("-2"), "{second}");

        // A cut that ends on a dash drops it rather than doubling it before the suffix.
        let label = format!("{} {}", "a".repeat(29), "b".repeat(10));
        let first = derive_id(&label, &taken(&[]));
        let second = derive_id(&label, &taken(&[&first]));
        assert_eq!(second, format!("{}-2", "a".repeat(29)));
    }

    #[test]
    fn arabic_letters_in_a_label_are_skipped() {
        assert_eq!(derive_id("Bar ي ك 2", &taken(&[])), "bar-2");
    }

    #[test]
    fn every_derived_id_is_one_the_settings_accept() {
        let labels = [
            "Counter 80 mm",
            "-Kitchen-",
            "چاپگر",
            "a--b",
            "Ünïcödé Prïnter",
            &"x y ".repeat(20),
        ];
        let mut ids = taken(&[]);
        for _ in 0..3 {
            for label in labels {
                let id = derive_id(label, &ids);
                assert!(valid(&id), "{label:?} gave {id:?}");
                assert!(ids.insert(id.clone()), "{id} given twice");
            }
        }
    }

    #[test]
    fn a_label_is_stored_with_persian_yeh_and_kaf() {
        assert_eq!(normalize_label("  چاپگر يك  "), "چاپگر یک");
    }
}
