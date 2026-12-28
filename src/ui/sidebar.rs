use eframe::egui::{self, Color32, CornerRadius, Rect, vec2};

use super::UnlokdApp;
use super::home::AuthState;
use super::page::Page;
use super::theme::{ACCENT, CARD_RAISED, MUTED, RADIUS, TEXT};

const ITEM_HEIGHT: f32 = 52.0;

impl UnlokdApp {
    pub(super) fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        for page in Page::MAIN {
            let busy = match page {
                Page::AutoUnlock => self.auto.running,
                Page::Spoofing => self.spoof.live,
                _ => false,
            };
            if nav_item(ui, page, self.page == page, busy, None).clicked() {
                self.page = page;
            }
        }

        let picture = match &self.auth {
            AuthState::Authenticated { profile } if !self.config.anonymous_mode => {
                profile.display_pic_raw.clone()
            }
            _ => None,
        };
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            for (page, picture) in [(Page::Account, picture), (Page::Settings, None)] {
                if nav_item(ui, page, self.page == page, false, picture).clicked() {
                    self.page = page;
                }
            }
        });
    }
}

fn nav_item(
    ui: &mut egui::Ui,
    page: Page,
    selected: bool,
    busy: bool,
    picture: Option<String>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), ITEM_HEIGHT),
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
    if selected || response.hovered() || response.has_focus() {
        let fill = if selected {
            CARD_RAISED
        } else {
            Color32::from_white_alpha(10)
        };
        ui.painter()
            .rect_filled(rect, CornerRadius::same(RADIUS), fill);
    }
    let icon_color = if selected {
        ACCENT
    } else if response.hovered() {
        TEXT
    } else {
        MUTED
    };

    let size = if picture.is_some() { 24.0 } else { 20.0 };
    let icon = Rect::from_center_size(rect.center_top() + vec2(0.0, 19.0), vec2(size, size));
    match picture {
        Some(url) => egui::Image::from_uri(url)
            .fit_to_exact_size(icon.size())
            .corner_radius(12)
            .paint_at(ui, icon),
        None => page
            .icon()
            .size(size)
            .color(icon_color)
            .stroke_width(1.75)
            .image()
            .paint_at(ui, icon),
    }
    if busy {
        ui.painter()
            .circle_filled(icon.right_top() + vec2(3.0, 1.0), 3.5, ACCENT);
    }
    ui.painter().text(
        rect.center_bottom() - vec2(0.0, 11.0),
        egui::Align2::CENTER_CENTER,
        page.title(),
        egui::FontId::proportional(11.0),
        if selected { TEXT } else { MUTED },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}
