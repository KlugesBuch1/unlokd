use egui_lucide::Lucide;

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

    pub(super) fn icon(self) -> Lucide {
        match self {
            Self::Games => Lucide::Gamepad2,
            Self::Achievements => Lucide::Trophy,
            Self::AutoUnlock => Lucide::LockOpen,
            Self::Spoofing => Lucide::ClockPlus,
            Self::Stats => Lucide::PencilLine,
            Self::Gamerpic => Lucide::ImageDown,
            Self::Settings => Lucide::Settings,
            Self::Account => Lucide::CircleUser,
        }
    }
}
