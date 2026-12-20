//! The UI text styles, in Roboto sizes and weights.
//!
//! The grid keeps its own font and atlas; this scale applies to the egui shell only.

use std::sync::Arc;

use egui::{FontFamily, FontId};

/// The egui family that holds the medium cut of the UI font.
pub const MEDIUM_FAMILY: &str = "ui-medium";

/// A text weight of the UI face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
}

/// One role of the Material type scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    HeadlineSmall,
    TitleLarge,
    TitleMedium,
    BodyLarge,
    BodyMedium,
    BodySmall,
    LabelLarge,
    LabelMedium,
    LabelSmall,
}

impl Style {
    /// The font size in logical points.
    pub const fn size(self) -> f32 {
        match self {
            Style::HeadlineSmall => 24.0,
            Style::TitleLarge => 22.0,
            Style::TitleMedium => 16.0,
            Style::BodyLarge => 16.0,
            Style::BodyMedium => 14.0,
            Style::BodySmall => 12.0,
            Style::LabelLarge => 14.0,
            Style::LabelMedium => 12.0,
            Style::LabelSmall => 11.0,
        }
    }

    /// The line height in logical points.
    pub const fn line(self) -> f32 {
        match self {
            Style::HeadlineSmall => 32.0,
            Style::TitleLarge => 28.0,
            Style::TitleMedium => 24.0,
            Style::BodyLarge => 24.0,
            Style::BodyMedium => 20.0,
            Style::BodySmall => 16.0,
            Style::LabelLarge => 20.0,
            Style::LabelMedium => 16.0,
            Style::LabelSmall => 16.0,
        }
    }

    /// The weight of the style.
    pub const fn weight(self) -> Weight {
        match self {
            Style::HeadlineSmall
            | Style::TitleLarge
            | Style::BodyLarge
            | Style::BodyMedium
            | Style::BodySmall => Weight::Regular,
            Style::TitleMedium => Weight::Medium,
            Style::LabelLarge | Style::LabelMedium | Style::LabelSmall => Weight::Medium,
        }
    }

    /// The egui font of the style: the proportional family for regular text, the medium
    /// family for medium text.
    pub fn font(self) -> FontId {
        match self.weight() {
            Weight::Regular => FontId::proportional(self.size()),
            Weight::Medium => FontId::new(self.size(), FontFamily::Name(Arc::from(MEDIUM_FAMILY))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_height_is_never_less_than_the_size() {
        let styles = [
            Style::HeadlineSmall,
            Style::TitleLarge,
            Style::TitleMedium,
            Style::BodyLarge,
            Style::BodyMedium,
            Style::BodySmall,
            Style::LabelLarge,
            Style::LabelMedium,
            Style::LabelSmall,
        ];
        for style in styles {
            assert!(style.line() >= style.size(), "{style:?}");
            assert!(style.size() >= 11.0, "{style:?}");
        }
    }

    #[test]
    fn labels_and_titles_use_the_medium_cut_and_body_uses_regular() {
        assert_eq!(Style::LabelLarge.weight(), Weight::Medium);
        assert_eq!(Style::TitleMedium.weight(), Weight::Medium);
        assert_eq!(Style::BodyMedium.weight(), Weight::Regular);
        assert_eq!(
            Style::LabelLarge.font().family,
            FontFamily::Name(Arc::from(MEDIUM_FAMILY))
        );
        assert_eq!(Style::BodyMedium.font().family, FontFamily::Proportional);
    }
}
