use eframe::egui::{self};
use egui_lucide::Lucide;

use super::UnlokdApp;
use super::home::AuthState;
use super::theme::{self, ERROR, MUTED, TEXT};
use crate::xbox::titles::{GameFilter, Title, TitlesList};

const MIN_CARD_W: f32 = 188.0;
const GAP: f32 = 12.0;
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
        let opened = paint_grid(ui, list, filter, &search);
        if let Some(title) = opened {
            let ctx = ui.ctx().clone();
            self.open_game_achievements(ctx, title);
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

fn paint_grid(
    ui: &mut egui::Ui,
    list: &TitlesList,
    filter: GameFilter,
    search: &str,
) -> Option<Title> {
    let matched: Vec<&Title> = list
        .titles
        .iter()
        .filter(|title| title.matches(filter, search))
        .collect();
    if matched.is_empty() {
        theme::empty(ui, Lucide::SearchX, "No games found.");
        return None;
    }

    let width = ui.available_width();
    let cols = ((width + GAP) / (MIN_CARD_W + GAP)).floor().max(1.0) as usize;
    let card_w = (width - GAP * (cols.saturating_sub(1) as f32)) / cols as f32;
    let card_h = card_w + 88.0;
    let rows = matched.len().div_ceil(cols);
    let mut opened = None;
    ui.spacing_mut().item_spacing.y = GAP;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show_rows(ui, card_h, rows, |ui, range| {
            for row in range {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = GAP;
                    for col in 0..cols {
                        let index = row * cols + col;
                        if let Some(title) = matched.get(index)
                            && title_card(ui, title, card_w, card_h).clicked()
                        {
                            opened = Some((*title).clone());
                        }
                    }
                });
            }
        });
    opened
}

fn title_card(ui: &mut egui::Ui, title: &Title, card_w: f32, card_h: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(card_w, card_h), egui::Sense::click());
    let name = title
        .name
        .as_deref()
        .filter(|name| !name.is_empty())
        .unwrap_or("Unknown");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, name));
    let active = response.hovered() || response.has_focus();
    let fill = if active {
        theme::CARD_HOVER
    } else {
        theme::CARD
    };
    let radius = theme::CARD_RADIUS;
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(radius), fill);
    let image = egui::Rect::from_min_size(rect.min, egui::vec2(card_w, card_w));
    theme::cover(
        ui,
        image,
        title.cover_url(),
        egui::CornerRadius {
            nw: radius,
            ne: radius,
            sw: 0,
            se: 0,
        },
    );

    let left = rect.left() + 12.0;
    let width = card_w - 24.0;
    let top = image.bottom();
    let galley = theme::fit_line(ui, name, theme::bold(13.5), TEXT, width);
    ui.painter()
        .galley(egui::pos2(left, top + 9.0), galley, TEXT);
    let galley = theme::fit_line(
        ui,
        &title.devices.join(", "),
        egui::FontId::proportional(11.5),
        MUTED,
        width,
    );
    ui.painter()
        .galley(egui::pos2(left, top + 29.0), galley, MUTED);

    let achievement = title.achievement.clone().unwrap_or_default();
    let bar = egui::Rect::from_min_size(egui::pos2(left, top + 52.0), egui::vec2(width, 4.0));
    theme::progress_bar(ui, bar, (achievement.progress_percentage / 100.0) as f32);
    let line = top + 71.0;
    ui.painter().text(
        egui::pos2(left, line),
        egui::Align2::LEFT_CENTER,
        format!("{} unlocked", achievement.current_achievements_whole()),
        egui::FontId::proportional(11.5),
        MUTED,
    );
    let score = ui.painter().text(
        egui::pos2(left + width, line),
        egui::Align2::RIGHT_CENTER,
        achievement.gamerscore_label(),
        egui::FontId::proportional(11.5),
        TEXT,
    );
    theme::gamerscore_icon(
        ui,
        egui::Rect::from_center_size(egui::pos2(score.left() - 9.0, line), egui::vec2(11.0, 11.0)),
    );
    if active {
        ui.painter().rect_stroke(
            rect,
            egui::CornerRadius::same(radius),
            egui::Stroke::new(1.0, theme::ACCENT.gamma_multiply(0.7)),
            egui::StrokeKind::Inside,
        );
    }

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
