//! Profiles and the look a profile brings with it.
//!
//! A profile may override the window's theme and font. The overrides are resolved over
//! the global settings: a field the profile leaves empty comes from the config, so the
//! two never disagree about an unset value. The launcher's search score lives here too,
//! because a profile name is what a person types to open one.

pub use crate::config::Overrides;
use crate::config::{Config, Profile};

/// The resolved look of the window while a pane has the keyboard.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub theme_name: String,
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: u16,
    pub font_bold_family: String,
    pub font_bold_weight: u16,
}

impl Look {
    /// Resolves the global look with `profile`'s overrides, or the global look alone
    /// when no profile pane has the focus.
    pub fn resolve(config: &Config, profile: Option<&Profile>) -> Self {
        let over = profile.map(|profile| &profile.look);
        Self {
            theme_name: over
                .and_then(|over| over.theme.clone())
                .unwrap_or_else(|| config.theme_name.clone()),
            font_family: over
                .and_then(|over| over.font_family.clone())
                .unwrap_or_else(|| config.font_family.clone()),
            font_size: over
                .and_then(|over| over.font_size)
                .unwrap_or(config.font_size),
            font_weight: over
                .and_then(|over| over.font_weight)
                .unwrap_or(config.font_weight),
            font_bold_family: over
                .and_then(|over| over.font_bold_family.clone())
                .unwrap_or_else(|| config.font_bold_family.clone()),
            font_bold_weight: over
                .and_then(|over| over.font_bold_weight)
                .unwrap_or(config.font_bold_weight),
        }
    }

    /// The font request the renderer takes.
    pub fn fonts(&self) -> crate::font::Fonts {
        crate::font::Fonts {
            family: self.font_family.clone(),
            weight: self.font_weight,
            bold_family: self.font_bold_family.clone(),
            bold_weight: self.font_bold_weight,
        }
    }
}

/// How well `query` matches `haystack`: higher is better, `None` means no match. Every
/// word of the query must be a subsequence of the haystack; a word that starts at a word
/// boundary or runs on from the previous letter scores higher, so two letters pick a
/// profile whose name they begin.
pub fn score(haystack: &str, query: &str) -> Option<i32> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    let hay = haystack.to_lowercase();
    let mut total = 0;
    for term in query.split_whitespace() {
        let mut from = 0;
        let mut last: Option<usize> = None;
        let mut term_score = 10;
        for needle in term.chars() {
            let rest = hay.get(from..)?;
            let offset = rest.find(needle)?;
            let at = from + offset;
            let word_start = at == 0
                || !hay[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric());
            if word_start {
                term_score += 8;
            }
            if last.is_some_and(|last| at == last + 1) {
                term_score += 12;
            }
            last = Some(at);
            from = at + needle.len_utf8();
        }
        total += term_score;
    }
    if hay.starts_with(&query) {
        total += 40;
    } else if hay.contains(&query) {
        total += 25;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::score;

    #[test]
    fn two_letters_pick_the_profile_name() {
        let work = score("Open profile: work", "wo").expect("a match");
        let other = score("New tab", "wo");
        assert_eq!(other, None);
        let edit = score("Edit profile: work", "wo").expect("a match");
        assert!(
            work >= edit,
            "the open rows tie, and their order puts Open first: {work} {edit}"
        );
    }

    #[test]
    fn fuzzy_letters_still_match_in_order() {
        assert!(score("Open profile: work", "wrk").is_some());
        assert!(score("Open profile: work", "kwr").is_none());
    }
}
