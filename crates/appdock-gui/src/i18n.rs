//! Bilingual localization (English default + Vietnamese).

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    Vietnamese,
}

impl Language {
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "EN",
            Self::Vietnamese => "VI",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Vietnamese => "Tiếng Việt",
        }
    }

    /// Selects English or Vietnamese text cleanly without heap allocation.
    pub const fn pick<'a>(self, en: &'a str, vi: &'a str) -> &'a str {
        match self {
            Self::English => en,
            Self::Vietnamese => vi,
        }
    }
}
