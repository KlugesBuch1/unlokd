use eframe::egui::{self};
use egui_lucide::Lucide;

use super::UnlokdApp;
use super::home::AuthState;
use super::page::Page;
use super::theme::{self, ERROR, MUTED, TEXT};
use crate::xbox::titles::{GameFilter, Title};

const MIN_CARD_W: f32 = 132.0;
const GAP: f32 = 16.0;
const NAME_H: f32 = 24.0;
pub(super) const INSPECTOR_W: f32 = 268.0;
const MOCK_AUTHORIZATION: &str = "XBL3.0 x=dev;mock";

impl UnlokdApp {
    pub(super) fn games_page(&mut self, ui: &mut egui::Ui) {
        let mut refresh = false;
        let mut search = false;
        ui.horizontal(|ui| {
            theme::segments(
                ui,
                &mut self.search_all,
                &[(false, "Your games"), (true, "All games")],
                theme::SEARCH_OUTER_HEIGHT,
            );
            if self.search_all {
                search = self.title_search_bar(ui);
                return;
            }
            theme::search_field(ui, &mut self.games_search, "Search your games", 200.0);
            filter_box(ui, &mut self.games_filter);
            if self.can_fetch_titles()
                && theme::plain_button(ui, "Refresh", true, theme::SEARCH_OUTER_HEIGHT).clicked()
            {
                refresh = true;
            }
            if let Some(total) = self.titles.as_ref().map(|list| list.titles.len())
                && ui.available_width() > 90.0
            {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new(format!("{total} games"))
                            .size(13.0)
                            .color(MUTED),
                    );
                });
            }
        });
        ui.add_space(12.0);
        if self.search_all {
            self.title_search_results(ui, search);
            return;
        }

        if refresh {
            let ctx = ui.ctx().clone();
            self.refresh_titles(ctx);
        }

        if self.titles_rx.is_some() && self.titles.is_none() {
            theme::loading(ui, "Loading games…");
            return;
        }

        if let Some(err) = self.titles_error.clone() {
            ui.label(egui::RichText::new(err).size(14.0).color(ERROR));
            ui.add_space(10.0);
            if theme::plain_button(ui, "Retry", true, 34.0).clicked() {
                let ctx = ui.ctx().clone();
                self.refresh_titles(ctx);
            }
            return;
        }

        if self.titles.is_none() {
            let message = self.games_placeholder();
            theme::empty(ui, Lucide::Gamepad2, message);
            return;
        }

        let filter = self.games_filter;
        let search = self.games_search.to_lowercase();
        let Some(list) = &self.titles else {
            return;
        };
        let matched: Vec<&Title> = list
            .titles
            .iter()
            .filter(|title| title.matches(filter, &search))
            .collect();
        if matched.is_empty() {
            theme::empty(ui, Lucide::SearchX, "No games found.");
            return;
        }
        let mut index = matched
            .iter()
            .position(|title| title.title_id.is_some() && title.title_id == self.game)
            .unwrap_or(0);
        let mut action = None;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            action = inspector(ui, matched[index]);
            ui.add_space(32.0);
            if ui.vertical(|ui| paint_grid(ui, &matched, &mut index)).inner {
                action = Some(GameAction::Open);
            }
        });
        let title = matched[index].clone();
        self.game = title.title_id.clone();
        let id = title.title_id.clone().unwrap_or_default();
        match action {
            Some(GameAction::Open) => {
                let ctx = ui.ctx().clone();
                self.open_game_achievements(ctx, title);
            }
            Some(GameAction::AutoUnlock) => {
                self.auto.title_id = id;
                self.page = Page::AutoUnlock;
            }
            Some(GameAction::Spoof) => {
                self.spoof.title_id = id;
                self.page = Page::Spoofing;
            }
            None => {}
        }
    }

    fn can_fetch_titles(&self) -> bool {
        self.signed_in_xuid().is_some()
    }

    pub(super) fn signed_in_xuid(&self) -> Option<String> {
        if self
            .xbox
            .as_ref()
            .is_some_and(|xbox| xbox.authorization == MOCK_AUTHORIZATION)
        {
            return None;
        }
        let AuthState::Authenticated { profile } = &self.auth else {
            return None;
        };
        profile.xuid.clone().filter(|xuid| !xuid.trim().is_empty())
    }

    fn games_placeholder(&self) -> &'static str {
        if self
            .xbox
            .as_ref()
            .is_some_and(|xbox| xbox.authorization == MOCK_AUTHORIZATION)
        {
            return "Developer preview does not load Xbox Live title history.";
        }
        "Xbox profile has no XUID."
    }

    pub(super) fn ensure_titles(&mut self, ctx: egui::Context) {
        if self.titles_rx.is_some() || self.titles.is_some() || self.titles_error.is_some() {
            return;
        }
        let Some(xuid) = self.signed_in_xuid() else {
            return;
        };
        let Some(authorization) = self.xbox.as_ref().map(|xbox| xbox.authorization.clone()) else {
            return;
        };
        self.spawn_titles(ctx, authorization, xuid);
    }

    pub(super) fn refresh_titles(&mut self, ctx: egui::Context) {
        self.clear_titles();
        self.ensure_titles(ctx);
    }

    pub(super) fn clear_titles(&mut self) {
        self.titles_epoch = self.titles_epoch.wrapping_add(1);
        self.titles_rx = None;
        self.titles = None;
        self.titles_error = None;
    }

    fn spawn_titles(&mut self, ctx: egui::Context, authorization: String, xuid: String) {
        self.titles_epoch = self.titles_epoch.wrapping_add(1);
        let epoch = self.titles_epoch;
        let language = crate::xbox::titles::accept_language(self.config.force_region);
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.titles_rx = Some(rx);
        self.runtime.spawn(async move {
            let result = crate::xbox::titles::fetch_title_history(&authorization, &xuid, &language)
                .await
                .map_err(|err| err.to_string());
            let _ = tx.send((epoch, result));
            ctx.request_repaint();
        });
    }

    pub(super) fn poll_titles(&mut self) {
        let epoch_now = self.titles_epoch;
        let ready = self.titles_rx.as_mut().and_then(|rx| match rx.try_recv() {
            Ok(update) => Some(update),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty) => None,
            Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                Some((epoch_now, Err("title history request was dropped".into())))
            }
        });
        let Some((epoch, result)) = ready else {
            return;
        };
        self.titles_rx = None;
        if epoch != self.titles_epoch {
            return;
        }
        match result {
            Ok(list) => {
                self.titles_error = None;
                self.titles = Some(list);
            }
            Err(err) => self.titles_error = Some(err),
        }
    }
}

enum GameAction {
    Open,
    AutoUnlock,
    Spoof,
}

/// The chosen game, large, with everything that can be done to it.
fn inspector(ui: &mut egui::Ui, title: &Title) -> Option<GameAction> {
    let mut action = None;
    let height = ui.available_height();
    let size = egui::vec2(INSPECTOR_W, height);
    ui.allocate_ui_with_layout(size, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_width(INSPECTOR_W);
        ui.spacing_mut().item_spacing.y = 4.0;
        inspected_cover(ui, title.cover_url(), height - 196.0);
        let name = title_name(title);
        ui.add(
            egui::Label::new(
                egui::RichText::new(name)
                    .font(theme::title(25.0))
                    .color(TEXT),
            )
            .wrap(),
        );
        ui.label(
            egui::RichText::new(title.devices.join(", "))
                .size(12.5)
                .color(MUTED),
        );
        let progress = title.achievement.clone().unwrap_or_default();
        ui.add_space(6.0);
        let (bar, _) = ui.allocate_exact_size(egui::vec2(INSPECTOR_W, 5.0), egui::Sense::hover());
        theme::progress_bar(ui, bar, (progress.progress_percentage / 100.0) as f32);
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            let unlocked = format!("{} unlocked", progress.current_achievements_whole());
            ui.label(egui::RichText::new(unlocked).size(13.0).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(progress.gamerscore_label())
                        .size(13.0)
                        .color(TEXT),
                );
                let (mark, _) =
                    ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                theme::gamerscore_icon(ui, mark);
            });
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if theme::primary_button(ui, "Open", true, 34.0).clicked() {
                action = Some(GameAction::Open);
            }
            if theme::plain_button(ui, "Auto Unlock", true, 34.0).clicked() {
                action = Some(GameAction::AutoUnlock);
            }
            if theme::plain_button(ui, "Spoof", true, 34.0).clicked() {
                action = Some(GameAction::Spoof);
            }
        });
    });
    action
}

/// The cover of the chosen game in a black frame, at most `height` tall.
pub(super) fn inspected_cover(ui: &mut egui::Ui, url: Option<String>, height: f32) {
    let side = height.clamp(96.0, INSPECTOR_W - 8.0);
    ui.add_space(6.0);
    let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(side), egui::Sense::hover());
    theme::slab(ui, rect, 7.0);
    theme::cover(ui, rect.shrink(4.0), url);
    ui.add_space(8.0);
}

pub(super) fn title_name(title: &Title) -> &str {
    title
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Unknown")
}

/// True when the chosen game should open: Enter, or a click on it while it is already chosen.
fn paint_grid(ui: &mut egui::Ui, titles: &[&Title], chosen: &mut usize) -> bool {
    // Room for the frame around the chosen cover and for the scroll bar.
    let width = ui.available_width() - 20.0;
    let cols = ((width + GAP) / (MIN_CARD_W + GAP)).floor().max(1.0) as usize;
    let card_w = (width - GAP * (cols - 1) as f32) / cols as f32;
    let card_h = card_w + NAME_H;
    let rows = titles.len().div_ceil(cols);
    let moved = grid_step(ui, *chosen, cols, titles.len());
    if let Some(next) = moved {
        *chosen = next;
    }
    let mut open = theme::pressed(ui, egui::Key::Enter);
    ui.spacing_mut().item_spacing.y = GAP;
    let list = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, card_h, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.spacing_mut().item_spacing.x = GAP;
                    for (index, title) in titles.iter().enumerate().skip(row * cols).take(cols) {
                        let current = index == *chosen;
                        if title_card(ui, title, card_w, current).clicked() {
                            open |= current;
                            *chosen = index;
                        }
                    }
                });
            }
        });
    if moved.is_some() {
        let top = (*chosen / cols) as f32 * (card_h + GAP);
        theme::keep_in_view(ui.ctx(), list, top, top + card_h);
    }
    open
}

/// Where the arrow keys lead from `index`.
fn grid_step(ui: &egui::Ui, index: usize, cols: usize, len: usize) -> Option<usize> {
    let next = if theme::pressed(ui, egui::Key::ArrowRight) {
        index + 1
    } else if theme::pressed(ui, egui::Key::ArrowLeft) {
        index.checked_sub(1)?
    } else if theme::pressed(ui, egui::Key::ArrowDown) {
        index + cols
    } else if theme::pressed(ui, egui::Key::ArrowUp) {
        index.checked_sub(cols)?
    } else {
        return None;
    };
    (next < len).then_some(next)
}

fn title_card(ui: &mut egui::Ui, title: &Title, width: f32, chosen: bool) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, width + NAME_H), egui::Sense::click());
    let name = title_name(title);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, chosen, name)
    });
    // The frame of the first row must not be cut off.
    let cover = egui::Rect::from_min_size(
        rect.min + egui::vec2(0.0, 6.0),
        egui::Vec2::splat(width - 6.0),
    );
    let hot = response.hovered() || response.has_focus();
    if chosen {
        theme::slab(ui, cover.expand(3.0), 4.0);
    } else if hot {
        ui.painter()
            .rect_filled(cover.expand(3.0), egui::CornerRadius::ZERO, theme::TEXT);
    }
    theme::cover(ui, cover, title.cover_url());
    if !chosen && !hot {
        ui.painter().rect_filled(
            cover,
            egui::CornerRadius::ZERO,
            egui::Color32::from_black_alpha(95),
        );
    }

    let progress = title
        .achievement
        .as_ref()
        .map_or(0.0, |progress| progress.progress_percentage);
    let percent = ui
        .painter()
        .layout_no_wrap(format!("{progress:.0}%"), theme::bold(11.0), TEXT);
    let tag = egui::Rect::from_min_max(
        cover.right_bottom() - percent.size() - egui::vec2(10.0, 4.0),
        cover.right_bottom(),
    );
    ui.painter()
        .rect_filled(tag, egui::CornerRadius::ZERO, theme::SHADE);
    ui.painter()
        .galley(tag.center() - percent.size() / 2.0, percent, TEXT);

    let color = if chosen { TEXT } else { MUTED };
    let font = if chosen {
        theme::bold(12.5)
    } else {
        egui::FontId::proportional(12.5)
    };
    let label = theme::fit_line(ui, name, font, color, cover.width());
    ui.painter()
        .galley(cover.left_bottom() + egui::vec2(0.0, 5.0), label, color);

    let title_id = title.title_id.as_deref().unwrap_or("—");
    let pfn = title.pfn.as_deref().unwrap_or("—");
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(format!("{name}\nTitle ID {title_id}\n{pfn}"))
}

fn filter_box(ui: &mut egui::Ui, filter: &mut GameFilter) {
    let height = theme::SEARCH_OUTER_HEIGHT;
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(filter.label().to_owned(), font, TEXT);
    let content_h = galley.size().y.max(ui.spacing().icon_width);
    let pad_y = ((height - content_h) * 0.5).max(0.0);
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(12.0, pad_y);
        ui.spacing_mut().interact_size.y = height;
        egui::ComboBox::from_id_salt("game_filter")
            .selected_text(filter.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                for choice in GameFilter::ALL {
                    ui.selectable_value(filter, choice, choice.label());
                }
            });
    });
}
