use eframe::egui;
use egui_lucide::Lucide;

use super::UnlokdApp;
use super::theme::{self, ERROR, GOLD, MUTED, TEXT};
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

    /// Shown instead of a page that needs an account.
    pub(super) fn sign_in_view(&mut self, ui: &mut egui::Ui) {
        ui.add_space((ui.available_height() * 0.5 - 130.0).max(12.0));
        let mut login = false;
        ui.vertical_centered(|ui| {
            ui.add(
                egui::Image::new(egui::include_image!("../../art/logo.svg"))
                    .fit_to_exact_size(egui::vec2(340.0, 116.0)),
            );
            ui.add_space(20.0);
            let busy = if matches!(self.auth, AuthState::Authenticating) {
                Some("Finish signing in in the other window.")
            } else if self.restoring || self.profile_rx.is_some() {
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
            // A token without a profile: the sign-in worked, loading the profile did not.
            if self.token.is_some() {
                if theme::plain_button(ui, "Sign out", true, 38.0).clicked() {
                    self.logout();
                }
            } else {
                ui.label(
                    egui::RichText::new("Sign in to see your games.")
                        .size(14.0)
                        .color(MUTED),
                );
                ui.add_space(12.0);
                login = theme::primary_button(ui, "Sign in with Microsoft", true, 38.0).clicked();
            }
        });
        if login {
            let ctx = ui.ctx().clone();
            self.start_login(ctx);
        }
    }
}

fn show_profile(ui: &mut egui::Ui, profile: &PersonResponse, anonymous: bool) -> bool {
    let mut logout = false;
    theme::card_frame()
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(84.0, 84.0), egui::Sense::hover());
                let picture = profile.display_pic_raw.as_deref().filter(|_| !anonymous);
                if let Some(url) = picture {
                    egui::Image::from_uri(url)
                        .fit_to_exact_size(rect.size())
                        .corner_radius(42)
                        .paint_at(ui, rect);
                } else {
                    ui.painter()
                        .circle_filled(rect.center(), 42.0, theme::CARD_RAISED);
                    Lucide::User
                        .size(32.0)
                        .color(MUTED)
                        .stroke_width(1.5)
                        .image()
                        .paint_at(
                            ui,
                            egui::Rect::from_center_size(rect.center(), egui::vec2(32.0, 32.0)),
                        );
                }
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.add_space(12.0);
                    let name = if anonymous {
                        "Signed in"
                    } else {
                        profile.gamertag.as_deref().unwrap_or("Signed in")
                    };
                    ui.label(
                        egui::RichText::new(name)
                            .font(theme::bold(24.0))
                            .color(TEXT),
                    );
                    if !anonymous {
                        ui.label(
                            egui::RichText::new(format!(
                                "{} Gamerscore",
                                profile.gamer_score.as_deref().unwrap_or("—")
                            ))
                            .size(15.0)
                            .color(GOLD),
                        );
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    logout = theme::plain_button(ui, "Sign out", true, 34.0).clicked();
                });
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
    ui.add_space(6.0);
    theme::card_frame()
        .inner_margin(egui::Margin::symmetric(20, 16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("account-facts")
                .num_columns(2)
                .spacing(egui::vec2(32.0, 14.0))
                .show(ui, |ui| {
                    for (label, value) in facts {
                        let Some(value) = value else { continue };
                        ui.label(egui::RichText::new(label).size(13.0).color(MUTED));
                        ui.add(
                            egui::Label::new(egui::RichText::new(value).size(14.0).color(TEXT))
                                .wrap(),
                        );
                        ui.end_row();
                    }
                });
        });
    logout
}
