use eframe::egui;

use super::UnlokdApp;
use super::theme::{self, ERROR, MUTED, TEXT};
use crate::config::DelayBand;

impl UnlokdApp {
    pub(super) fn settings_form(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(680.0);
                let config = &mut self.config;
                let mut changed = false;
                group(ui, "General", |ui| {
                    changed |= setting_row(
                        ui,
                        "Anonymous mode",
                        "Hides your gamertag, gamerpic and XUID in the app.",
                        &mut config.anonymous_mode,
                    );
                    ui.separator();
                    changed |= setting_row(
                        ui,
                        "Force region",
                        "Asks Xbox for everything in English (US). Recommended.",
                        &mut config.force_region,
                    );
                });
                group(ui, "Achievements", |ui| {
                    changed |= setting_row(
                        ui,
                        "Show \u{201c}Unlock all\u{201d}",
                        "Adds a button that unlocks everything left in a game at once.",
                        &mut config.enable_unlock_all,
                    );
                    ui.separator();
                    changed |= setting_row(
                        ui,
                        "Spoof the open game",
                        "Shows you as playing the game you have open under Achievements.",
                        &mut config.spoof_open_achievements,
                    );
                });
                group(ui, "Random delays", |ui| {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Moves the delays of Auto Unlock up or down by a random amount in the range. Delays over 5 hours are replaced instead.",
                        )
                        .size(12.5)
                        .color(MUTED),
                    );
                    ui.add_space(6.0);
                    let delays = &mut config.randomize_delays;
                    changed |= band_row(ui, "Over 1 minute", "sec", &mut delays.over_1_min);
                    changed |= band_row(ui, "Over 10 minutes", "sec", &mut delays.over_10_min);
                    changed |= band_row(ui, "Over 1 hour", "min", &mut delays.over_1_hour);
                    changed |= band_row(ui, "Over 5 hours", "hrs", &mut delays.over_5_hours);
                });

                if changed {
                    self.save_error = self.config.save().err().map(|err| err.to_string());
                    if let Some(err) = &self.save_error {
                        tracing::error!(error = %err, "failed to save config");
                    }
                }
                if let Some(err) = &self.save_error {
                    ui.label(
                        egui::RichText::new(format!("Could not save settings. {err}"))
                            .size(13.0)
                            .color(ERROR),
                    );
                }
            });
    }
}

fn group(ui: &mut egui::Ui, title: &str, rows: impl FnOnce(&mut egui::Ui)) {
    ui.label(
        egui::RichText::new(title)
            .font(theme::bold(13.0))
            .color(MUTED),
    );
    ui.add_space(2.0);
    theme::card_frame()
        .inner_margin(egui::Margin::symmetric(16, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            rows(ui);
        });
    ui.add_space(14.0);
}

fn setting_row(ui: &mut egui::Ui, label: &str, about: &str, value: &mut bool) -> bool {
    ui.horizontal(|ui| {
        ui.set_min_height(48.0);
        ui.vertical(|ui| {
            ui.add_space(5.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(egui::RichText::new(label).size(14.5).color(TEXT));
            ui.label(egui::RichText::new(about).size(12.5).color(MUTED));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            theme::switch(ui, label, value)
        })
        .inner
    })
    .inner
}

fn band_row(ui: &mut egui::Ui, label: &str, unit: &str, band: &mut DelayBand) -> bool {
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        changed |= theme::switch(ui, label, &mut band.enabled);
        ui.label(egui::RichText::new(label).size(14.0).color(TEXT));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_sized(
                egui::vec2(28.0, 18.0),
                egui::Label::new(egui::RichText::new(unit).size(12.0).color(MUTED)),
            );
            ui.add_space(10.0);
            changed |= number_field(ui, &mut band.max);
            ui.add_space(6.0);
            ui.label(egui::RichText::new("–").size(13.0).color(MUTED));
            ui.add_space(6.0);
            changed |= number_field(ui, &mut band.min);
        });
    });
    changed
}

fn number_field(ui: &mut egui::Ui, value: &mut u64) -> bool {
    let mut text = value.to_string();
    let response = ui.add(
        egui::TextEdit::singleline(&mut text)
            .desired_width(48.0)
            .font(egui::FontId::monospace(13.0))
            .horizontal_align(egui::Align::Center)
            .margin(egui::Margin::symmetric(6, 4)),
    );
    if response.changed()
        && let Ok(parsed) = text.trim().parse::<u64>()
    {
        *value = parsed;
        return true;
    }
    false
}
