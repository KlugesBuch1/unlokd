#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Games,
    Achievements,
    AutoUnlock,
    Spoofing,
    Stats,
    Gamerpic,
    Settings,
    Account,
}

impl Page {
    pub(super) const MAIN: [Self; 6] = [
        Self::Games,
        Self::Achievements,
        Self::AutoUnlock,
        Self::Spoofing,
        Self::Stats,
        Self::Gamerpic,
    ];

    pub(super) const ALL: [Self; 8] = [
        Self::Games,
        Self::Achievements,
        Self::AutoUnlock,
        Self::Spoofing,
        Self::Stats,
        Self::Gamerpic,
        Self::Settings,
        Self::Account,
    ];

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::Games => "Games",
            Self::Achievements => "Achievements",
            Self::AutoUnlock => "Auto Unlock",
            Self::Spoofing => "Spoofing",
            Self::Stats => "Stats",
            Self::Gamerpic => "Gamerpics",
            Self::Settings => "Settings",
            Self::Account => "Account",
        }
    }

    /// The keys that work on this page and what they do.
    pub(super) fn keys(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Games => &[("Arrows", "Choose"), ("Enter", "Open")],
            Self::Achievements => &[("Up / Down", "Choose"), ("Esc", "Back")],
            _ => &[("Esc", "Back")],
        }
    }
}
