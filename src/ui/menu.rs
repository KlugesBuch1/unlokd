use eframe::egui::{self, Align2, Color32, FontId, Key, Rect, Stroke, pos2, vec2};

use super::UnlokdApp;
use super::home::AuthState;
use super::page::Page;
use super::theme::{self, BORDER, MUTED, TEXT};

const HEADER_HEIGHT: f32 = 50.0;
const FOOTER_HEIGHT: f32 = 38.0;

impl UnlokdApp {
    /// The pages along the top, with the keys that go through them.
    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        self.page_keys(ui);
        egui::Panel::top("header")
            .exact_size(HEADER_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 0)))
            .show(ui, |ui| {
                theme::rule(ui, ui.max_rect().shrink2(vec2(0.0, 1.0)));
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing.x = 20.0;
                    key_cap(ui, "Q");
                    for page in Page::MAIN {
                        self.tab(ui, page);
                    }
                    key_cap(ui, "E");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        self.account_tab(ui);
                        self.tab(ui, Page::Settings);
                    });
                });
            });
    }

    fn page_keys(&mut self, ui: &egui::Ui) {
        if self.auto.dialog_open() {
            return;
        }
        let count = Page::ALL.len();
        let index = Page::ALL.iter().position(|page| *page == self.page);
        let index = index.unwrap_or(0);
        if theme::pressed(ui, Key::E) {
            self.page = Page::ALL[(index + 1) % count];
        } else if theme::pressed(ui, Key::Q) {
            self.page = Page::ALL[(index + count - 1) % count];
        } else {
            if theme::pressed(ui, Key::Escape) {
                self.page = Page::Games;
            }
            return;
        }
        self.title_screen = false;
    }

    fn tab(&mut self, ui: &mut egui::Ui, page: Page) {
        let selected = self.page == page;
        let font = theme::title(17.0);
        let galley = ui
            .painter()
            .layout_no_wrap(page.title().to_owned(), font.clone(), TEXT);
        let (rect, response) = ui.allocate_exact_size(
            vec2(galley.size().x, HEADER_HEIGHT - 12.0),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                selected,
                page.title(),
            )
        });
        let hot = response.hovered() || response.has_focus();
        if selected || hot {
            theme::glow_text(
                ui,
                rect.left_center(),
                Align2::LEFT_CENTER,
                page.title(),
                font,
            );
        } else {
            ui.painter().text(
                rect.left_center(),
                Align2::LEFT_CENTER,
                page.title(),
                font,
                MUTED,
            );
        }
        if selected {
            ui.painter()
                .hline(rect.x_range(), rect.bottom() - 4.0, Stroke::new(2.0, TEXT));
        }
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.page = page;
            self.title_screen = false;
        }
    }

    fn account_tab(&mut self, ui: &mut egui::Ui) {
        let picture = match &self.auth {
            AuthState::Authenticated { profile } if !self.config.anonymous_mode => {
                profile.display_pic_raw.clone()
            }
            _ => None,
        };
        let Some(url) = picture else {
            self.tab(ui, Page::Account);
            return;
        };
        let (rect, response) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, true, Page::Account.title())
        });
        let hot = response.hovered() || response.has_focus();
        if hot || self.page == Page::Account {
            theme::slab(ui, rect.expand(2.0), 3.0);
        }
        egui::Image::from_uri(url)
            .fit_to_exact_size(rect.size())
            .paint_at(ui, rect);
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(Page::Account.title())
            .clicked()
        {
            self.page = Page::Account;
            self.title_screen = false;
        }
    }

    /// What is going on, and what the keys do.
    pub(super) fn footer(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("footer")
            .exact_size(FOOTER_HEIGHT)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin::symmetric(28, 0)))
            .show(ui, |ui| {
                let bar = ui.max_rect();
                ui.painter()
                    .hline(bar.x_range(), bar.top(), Stroke::new(1.0, BORDER));
                ui.horizontal_centered(|ui| {
                    if self.spoof.live {
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(56.0, 20.0), egui::Sense::hover());
                        super::spoofing::heartbeat(ui, rect, true, 1);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let keys = if self.page == Page::Games && self.search_all {
                            &[]
                        } else {
                            self.page.keys()
                        };
                        for (key, does) in keys.iter().rev() {
                            ui.label(egui::RichText::new(*does).size(12.5).color(MUTED));
                            key_cap(ui, key);
                            ui.add_space(8.0);
                        }
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let text = egui::RichText::new(self.status()).size(12.5).color(MUTED);
                            ui.add(egui::Label::new(text).truncate());
                        });
                    });
                });
            });
    }

    fn status(&self) -> String {
        let mut parts = Vec::new();
        if self.auto.running {
            parts.push("Auto Unlock is running".to_owned());
        }
        if self.spoof.live {
            parts.push(format!("Spoofing {}", self.spoof.active_name));
        }
        parts.extend(self.events_sync.clone());
        parts.join("  ·  ")
    }
}

fn key_cap(ui: &mut egui::Ui, key: &str) {
    let galley = ui
        .painter()
        .layout_no_wrap(key.to_owned(), theme::bold(11.0), TEXT);
    let width = (galley.size().x + 12.0).max(20.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 20.0), egui::Sense::hover());
    ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::same(3),
        Stroke::new(1.0, TEXT),
        egui::StrokeKind::Inside,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, TEXT);
}

/// A line of the start screen.
pub(super) fn start_item(ui: &mut egui::Ui, label: &str, size: f32) -> bool {
    let galley =
        ui.painter()
            .layout_no_wrap(label.to_owned(), theme::title(size), Color32::PLACEHOLDER);
    let (rect, response) =
        ui.allocate_exact_size(galley.size() + vec2(24.0, 8.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    if response.hovered() || response.has_focus() {
        theme::glow_text(
            ui,
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::title(size),
        );
    } else {
        ui.painter().galley(
            Rect::from_center_size(rect.center(), galley.size()).min,
            galley,
            TEXT,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

/// Smaller print under the start screen.
pub(super) fn version(ui: &egui::Ui, rect: Rect) {
    ui.painter().text(
        pos2(rect.center().x, rect.bottom()),
        Align2::CENTER_BOTTOM,
        concat!("Version ", env!("CARGO_PKG_VERSION")),
        FontId::proportional(12.0),
        MUTED,
    );
}
