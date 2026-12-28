use eframe::egui;
use egui_lucide::Lucide;

use super::UnlokdApp;
use super::menu::start_item;
use super::page::Page;
use super::theme::{self, ERROR, MUTED, TEXT};
use crate::xbox::profile::PersonResponse;

pub(super) enum AuthUpdate {
    Waiting,
    Token(crate::auth::MicrosoftOAuthResponse),
    Failed(String),
}

pub(super) enum AuthState {
    Disconnected,
    Authenticating,
    Authenticated { profile: PersonResponse },
}

impl UnlokdApp {
    pub(super) fn account_page(&mut self, ui: &mut egui::Ui) {
        let AuthState::Authenticated { profile } = &self.auth else {
            return;
        };
        let profile = profile.clone();
        let anonymous = self.config.anonymous_mode;
        let logout = ui
            .vertical(|ui| {
                ui.set_max_width(680.0);
                show_profile(ui, &profile, anonymous)
            })
            .inner;
        if logout {
            self.logout();
        }
    }

    /// Shown until Play is pressed, and instead of a page that needs an account.
    pub(super) fn start_screen(&mut self, ui: &mut egui::Ui) {
        let screen = ui.available_rect_before_wrap();
        super::menu::version(ui, screen);
        ui.add_space((screen.height() * 0.5 - 200.0).max(12.0));
        let mut login = false;
        ui.vertical_centered(|ui| {
            super::backdrop::wordmark(ui, 660.0);
            ui.add_space(26.0);
            let restoring = self.restoring || self.profile_rx.is_some();
            // Play works while the account still loads, which goes on behind it.
            let playable = self.title_screen && self.config.title_screen;
            let playable = playable && (self.signed_in() || restoring);
            let busy = if playable {
                None
            } else if matches!(self.auth, AuthState::Authenticating) {
                Some("Finish signing in in the other window.")
            } else if restoring {
                Some("Signing you in…")
            } else {
                None
            };
            if let Some(message) = busy {
                ui.spinner();
                ui.add_space(8.0);
                ui.label(egui::RichText::new(message).size(14.0).color(MUTED));
                return;
            }
            if let Some(err) = &self.profile_error {
                ui.label(egui::RichText::new(err).size(14.0).color(ERROR));
                ui.add_space(12.0);
            }
            if playable {
                if start_item(ui, "Play", 32.0) || theme::pressed(ui, egui::Key::Enter) {
                    self.title_screen = false;
                }
            } else if self.token.is_some() {
                // The sign-in worked, loading the profile did not.
                if start_item(ui, "Sign out", 28.0) {
                    self.logout();
                }
            } else {
                login = start_item(ui, "Sign in with Microsoft", 28.0);
            }
            if start_item(ui, "Settings", 22.0) {
                self.page = Page::Settings;
            }
            if start_item(ui, "Quit", 22.0) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });
        if login {
            self.title_screen = false;
            let ctx = ui.ctx().clone();
            self.start_login(ctx);
        }
    }
}

fn show_profile(ui: &mut egui::Ui, profile: &PersonResponse, anonymous: bool) -> bool {
    let mut logout = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
        theme::slab(ui, rect, 4.0);
        let picture = rect.shrink(4.0);
        match profile.display_pic_raw.as_deref().filter(|_| !anonymous) {
            Some(url) => egui::Image::from_uri(url)
                .fit_to_exact_size(picture.size())
                .paint_at(ui, picture),
            None => Lucide::User
                .size(36.0)
                .color(theme::ON_SLAB)
                .stroke_width(1.5)
                .image()
                .paint_at(
                    ui,
                    egui::Rect::from_center_size(rect.center(), egui::vec2(36.0, 36.0)),
                ),
        }
        ui.add_space(14.0);
        ui.vertical(|ui| {
            ui.set_width((ui.available_width() - 110.0).max(80.0));
            ui.add_space(14.0);
            let name = if anonymous {
                "Signed in"
            } else {
                profile.gamertag.as_deref().unwrap_or("Signed in")
            };
            theme::heading(ui, name, 34.0);
            if !anonymous {
                let score = profile.gamer_score.as_deref().unwrap_or("—");
                ui.label(
                    egui::RichText::new(format!("{score} Gamerscore"))
                        .size(15.0)
                        .color(MUTED),
                );
            }
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            logout = theme::plain_button(ui, "Sign out", true, 34.0).clicked();
        });
    });

    let shown = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());
    let facts = [
        ("XUID", shown(&profile.xuid).filter(|_| !anonymous)),
        (
            "Modern gamertag",
            shown(&profile.modern_gamertag).filter(|_| !anonymous),
        ),
        ("Account tier", shown(&profile.account_tier)),
        ("Reputation", shown(&profile.reputation)),
        ("Location", shown(&profile.location)),
        ("Bio", shown(&profile.bio)),
    ];
    ui.add_space(26.0);
    egui::Grid::new("account-facts")
        .num_columns(2)
        .spacing(egui::vec2(36.0, 14.0))
        .show(ui, |ui| {
            for (label, value) in facts {
                let Some(value) = value else { continue };
                ui.label(egui::RichText::new(label).size(13.5).color(MUTED));
                ui.add(egui::Label::new(egui::RichText::new(value).size(14.5).color(TEXT)).wrap());
                ui.end_row();
            }
        });
    logout
}
