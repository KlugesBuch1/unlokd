use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use egui_lucide::Lucide;

pub const CANVAS: Color32 = Color32::from_rgb(0x0F, 0x11, 0x19);
pub const SIDEBAR: Color32 = Color32::from_rgb(0x0A, 0x0C, 0x13);
pub const CARD: Color32 = Color32::from_rgb(0x18, 0x1B, 0x27);
pub const CARD_HOVER: Color32 = Color32::from_rgb(0x21, 0x25, 0x36);
pub const CARD_RAISED: Color32 = Color32::from_rgb(0x2B, 0x30, 0x46);
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(22, 22, 22, 22);
pub const CARD_BORDER: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
pub const TEXT: Color32 = Color32::from_rgb(0xF1, 0xF3, 0xFA);
pub const MUTED: Color32 = Color32::from_rgb(0x98, 0x9E, 0xB5);
pub const ACCENT: Color32 = Color32::from_rgb(0x8D, 0xA6, 0xF8);
pub const ACCENT_HOVER: Color32 = Color32::from_rgb(0xA9, 0xBC, 0xFF);
pub const ON_ACCENT: Color32 = Color32::from_rgb(0x0C, 0x11, 0x30);
pub const GOLD: Color32 = Color32::from_rgb(0xF3, 0xC9, 0x69);
pub const ERROR: Color32 = Color32::from_rgb(232, 120, 128);
pub const WARN: Color32 = Color32::from_rgb(232, 186, 96);
pub const RADIUS: u8 = 8;
pub(super) const SEARCH_HEIGHT: f32 = 36.0;
pub(super) const SEARCH_OUTER_HEIGHT: f32 = SEARCH_HEIGHT + 2.0;
pub const CARD_RADIUS: u8 = 12;
pub const TITLE_BAR_HEIGHT: f32 = 38.0;
pub(super) fn gamerscore_icon(ui: &egui::Ui, rect: egui::Rect) {
    egui::Image::new(egui::include_image!("../../assets/img/gamerscore.svg"))
        .fit_to_exact_size(rect.size())
        .paint_at(ui, rect);
}

pub(super) fn search_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    input_field(ui, text, hint, width, true)
}

pub(super) fn text_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    input_field(ui, text, hint, width, false)
}

fn input_field(
    ui: &mut egui::Ui,
    text: &mut String,
    hint: &str,
    width: f32,
    search: bool,
) -> egui::Response {
    let icon = if search { 16.0 } else { 0.0 };
    let inner = width - 24.0;
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(egui::Margin::symmetric(12, 0))
        .show(ui, |ui| {
            ui.set_width(inner);
            ui.set_max_height(SEARCH_HEIGHT);
            ui.horizontal_centered(|ui| {
                if search {
                    ui.add(
                        Lucide::Search
                            .size(icon)
                            .color(MUTED)
                            .stroke_width(1.75)
                            .image(),
                    );
                }
                ui.add(
                    egui::TextEdit::singleline(text)
                        .hint_text(hint)
                        .desired_width(inner - icon - 12.0)
                        .frame(egui::Frame::NONE)
                        .font(egui::FontId::proportional(14.0))
                        .vertical_align(egui::Align::Center)
                        .margin(egui::Margin::symmetric(2, 0))
                        .min_size(egui::vec2(80.0, SEARCH_HEIGHT)),
                )
            })
            .inner
        })
        .inner
}

/// The main action of a page.
pub(super) fn primary_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    height: f32,
) -> egui::Response {
    button(ui, label, enabled, height, true)
}

/// Every other action.
pub(super) fn plain_button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    height: f32,
) -> egui::Response {
    button(ui, label, enabled, height, false)
}

fn button(
    ui: &mut egui::Ui,
    label: &str,
    enabled: bool,
    height: f32,
    primary: bool,
) -> egui::Response {
    let color = match (enabled, primary) {
        (false, _) => MUTED,
        (true, true) => ON_ACCENT,
        (true, false) => TEXT,
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), bold(13.5), color);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 28.0, height),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let hovered = enabled && response.hovered();
    let fill = match (enabled && primary, hovered) {
        (true, true) => ACCENT_HOVER,
        (true, false) => ACCENT,
        (false, true) => CARD_RAISED,
        (false, false) => CARD_HOVER,
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(RADIUS), fill);
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(RADIUS),
            Stroke::new(1.5, TEXT),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, color);
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

/// A few choices side by side, of which one is on.
pub(super) fn segments<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    value: &mut T,
    choices: &[(T, &str)],
    height: f32,
) {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (choice, label) in choices {
                let selected = value == choice;
                let color = if selected { TEXT } else { MUTED };
                let galley = ui
                    .painter()
                    .layout_no_wrap((*label).to_owned(), bold(13.0), color);
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(galley.size().x + 24.0, height - 6.0),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::WidgetType::SelectableLabel,
                        true,
                        selected,
                        *label,
                    )
                });
                if selected || response.hovered() {
                    let fill = if selected { CARD_RAISED } else { CARD_HOVER };
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(RADIUS - 2), fill);
                }
                ui.painter()
                    .galley(rect.center() - galley.size() / 2.0, galley, color);
                if response
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    *value = *choice;
                }
            }
        });
}

pub(super) fn switch(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(36.0, 20.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });
    let fill = if *value { ACCENT } else { CARD_RAISED };
    ui.painter()
        .rect_filled(rect, egui::CornerRadius::same(10), fill);
    let knob = if *value { ON_ACCENT } else { MUTED };
    let knob_x = if *value {
        rect.right() - 10.0
    } else {
        rect.left() + 10.0
    };
    ui.painter()
        .circle_filled(egui::pos2(knob_x, rect.center().y), 7.0, knob);
    let toggled = response.clicked();
    if toggled {
        *value = !*value;
    }
    response.on_hover_cursor(egui::CursorIcon::PointingHand);
    toggled
}

/// What a page shows while it has nothing else to show.
pub(super) fn empty(ui: &mut egui::Ui, icon: Lucide, message: &str) {
    ui.add_space((ui.available_height() * 0.5 - 70.0).max(24.0));
    ui.vertical_centered(|ui| {
        ui.add(icon.size(34.0).color(MUTED).stroke_width(1.5).image());
        ui.add_space(10.0);
        ui.label(egui::RichText::new(message).size(14.0).color(MUTED));
    });
}

pub(super) fn loading(ui: &mut egui::Ui, message: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.label(egui::RichText::new(message).size(14.0).color(MUTED));
    });
    ui.ctx().request_repaint();
}

/// One line of text that ends in "…" when it is too long.
pub(super) fn fit_line(
    ui: &egui::Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(
        text.replace(['\n', '\r'], " "),
        egui::TextFormat {
            font_id: font,
            color,
            ..Default::default()
        },
    );
    job.wrap.max_width = width.max(1.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}

pub(super) fn cover(ui: &egui::Ui, rect: egui::Rect, url: Option<String>, radius: CornerRadius) {
    ui.painter().rect_filled(rect, radius, CARD_RAISED);
    let icon = egui::Vec2::splat((rect.width() * 0.22).clamp(18.0, 40.0));
    match url {
        Some(url) => egui::Image::from_uri(url)
            .fit_to_exact_size(rect.size())
            .corner_radius(radius)
            .paint_at(ui, rect),
        None => Lucide::Gamepad2
            .size(icon.x)
            .color(MUTED)
            .stroke_width(1.5)
            .image()
            .paint_at(ui, egui::Rect::from_center_size(rect.center(), icon)),
    }
}

pub(super) fn progress_bar(ui: &egui::Ui, rect: egui::Rect, fraction: f32) {
    let radius = CornerRadius::same((rect.height() / 2.0) as u8);
    ui.painter().rect_filled(rect, radius, CARD_RAISED);
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * fraction).max(rect.height()));
        ui.painter().rect_filled(fill, radius, ACCENT);
    }
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
    });
    install_fonts(ctx);
}

pub(super) fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("Bold".into()))
}

// Windows' own typeface. egui's stays behind it for the characters it lacks.
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut bold = fonts.families[&egui::FontFamily::Proportional].clone();
    for (name, file) in [("Segoe", "segoeui.ttf"), ("Segoe Semibold", "seguisb.ttf")] {
        let Ok(bytes) = std::fs::read(format!(r"C:\Windows\Fonts\{file}")) else {
            continue;
        };
        fonts
            .font_data
            .insert(name.into(), egui::FontData::from_owned(bytes).into());
        bold.insert(0, name.into());
        if name == "Segoe" {
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, name.into());
        }
    }
    // Behind the others, for titles with symbols or Japanese: "KINGDOM HEARTS Ⅲ".
    // Yu Gothic sits too high next to Segoe UI, so it is moved down.
    for (name, file, down) in [
        ("Symbols", "seguisym.ttf", 0.0),
        ("Japanese", "YuGothM.ttc", 0.38),
    ] {
        let Ok(bytes) = std::fs::read(format!(r"C:\Windows\Fonts\{file}")) else {
            continue;
        };
        let font = egui::FontData::from_owned(bytes).tweak(egui::FontTweak {
            y_offset_factor: down,
            ..Default::default()
        });
        fonts.font_data.insert(name.into(), font.into());
        bold.push(name.into());
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push(name.into());
    }
    fonts
        .families
        .insert(egui::FontFamily::Name("Bold".into()), bold);
    ctx.set_fonts(fonts);
}

pub(super) fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, CARD_BORDER))
        .corner_radius(CornerRadius::same(CARD_RADIUS))
        .inner_margin(egui::Margin::same(16))
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.panel_fill = CANVAS;
    visuals.window_fill = CARD;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::same(CARD_RADIUS);
    visuals.menu_corner_radius = CornerRadius::same(RADIUS);
    visuals.window_shadow = egui::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.extreme_bg_color = CARD;
    visuals.text_edit_bg_color = Some(CARD);
    visuals.faint_bg_color = CARD_HOVER;
    visuals.selection.bg_fill = ACCENT.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    let radius = CornerRadius::same(RADIUS);
    let border = Stroke::new(1.0, BORDER);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = radius;
        widget.bg_stroke = border;
        widget.fg_stroke = Stroke::new(1.0, TEXT);
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.inactive.bg_fill = CARD_RAISED;
    visuals.widgets.inactive.weak_bg_fill = CARD;
    visuals.widgets.hovered.bg_fill = CARD_HOVER;
    visuals.widgets.hovered.weak_bg_fill = CARD_HOVER;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT.gamma_multiply(0.6));
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.weak_bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    visuals.widgets.open.bg_fill = CARD;
    visuals.widgets.open.weak_bg_fill = CARD;

    visuals
}
