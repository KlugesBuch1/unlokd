use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use egui_lucide::Lucide;

pub const CANVAS: Color32 = Color32::from_rgb(0x0F, 0x0D, 0x0D);
/// The lightest the mist behind a page gets.
pub const MIST: Color32 = Color32::from_rgb(0x4A, 0x3F, 0x3D);
/// Dialogs, menus and hints, which lie on top of a page.
pub const RAISED: Color32 = Color32::from_rgb(0x1B, 0x17, 0x16);
pub const CARD: Color32 = Color32::from_rgba_premultiplied(9, 8, 8, 90);
pub const CARD_HOVER: Color32 = Color32::from_rgba_premultiplied(34, 29, 28, 60);
pub const CARD_RAISED: Color32 = Color32::from_rgb(0x33, 0x2C, 0x2A);
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(66, 58, 55, 66);
pub const TEXT: Color32 = Color32::from_rgb(0xEA, 0xE2, 0xD8);
pub const MUTED: Color32 = Color32::from_rgb(0xB3, 0xA7, 0x9E);
/// The red of the logo.
pub const ACCENT: Color32 = Color32::from_rgb(0xD0, 0x2C, 0x20);
pub const SLAB: Color32 = Color32::from_rgb(0x9A, 0x16, 0x10);
pub const SHADE: Color32 = Color32::from_rgb(0x0A, 0x08, 0x08);
/// The red copy that everything chosen leaves behind it, like the logo.
pub const GHOST: Color32 = Color32::from_rgba_premultiplied(128, 20, 14, 190);
const SLAB_GHOST: Color32 = Color32::from_rgba_premultiplied(74, 12, 9, 205);
pub const ON_SLAB: Color32 = Color32::from_rgb(0xFB, 0xF3, 0xE9);
pub const ON_SLAB_MUTED: Color32 = Color32::from_rgb(0xEB, 0xC4, 0xBA);
pub const ERROR: Color32 = Color32::from_rgb(0xFF, 0x86, 0x76);
pub const WARN: Color32 = Color32::from_rgb(0xE8, 0xB9, 0x60);
pub(super) const SEARCH_HEIGHT: f32 = 34.0;
pub(super) const SEARCH_OUTER_HEIGHT: f32 = SEARCH_HEIGHT;
pub const TITLE_BAR_HEIGHT: f32 = 34.0;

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
    let inner = width - 20.0;
    let field = egui::Frame::new()
        .fill(CARD)
        .inner_margin(egui::Margin::symmetric(10, 0))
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
        });
    let line = if field.inner.has_focus() {
        Stroke::new(2.0, ACCENT)
    } else {
        Stroke::new(1.0, TEXT)
    };
    let rect = field.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - line.width / 2.0, line);
    field.inner
}

/// A red slab with its ghost: whatever is chosen or meant to be pressed.
pub(super) fn slab(ui: &egui::Ui, rect: egui::Rect, ghost: f32) {
    offset_rect(ui, rect, ghost, SLAB, SLAB_GHOST);
}

/// A dark slab to read on, with a red ghost.
pub(super) fn panel(ui: &egui::Ui, rect: egui::Rect, ghost: f32) {
    offset_rect(ui, rect, ghost, SHADE, SLAB);
}

fn offset_rect(ui: &egui::Ui, rect: egui::Rect, ghost: f32, fill: Color32, behind: Color32) {
    let painter = ui.painter();
    painter.rect_filled(
        rect.translate(egui::vec2(ghost, -ghost * 0.6)),
        CornerRadius::ZERO,
        behind,
    );
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
}

/// Text with the same ghost behind it.
pub(super) fn ghost_text(
    ui: &egui::Ui,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    font: egui::FontId,
    ghost: f32,
) -> egui::Rect {
    let painter = ui.painter();
    painter.text(
        pos + egui::vec2(ghost, -ghost * 0.5),
        anchor,
        text,
        font.clone(),
        GHOST,
    );
    painter.text(pos, anchor, text, font, TEXT)
}

/// A heading that takes up one line and is cut when it is too long.
pub(super) fn heading(ui: &mut egui::Ui, text: &str, size: f32) {
    let width = ui.available_width();
    let galley = fit_line(ui, text, title(size), TEXT, width);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    let ghost = fit_line(ui, text, title(size), GHOST, width);
    let shift = size / 14.0;
    ui.painter()
        .galley(rect.min + egui::vec2(shift, -shift * 0.5), ghost, GHOST);
    ui.painter().galley(rect.min, galley, TEXT);
}

/// True when the key was pressed while nothing is being typed or focused.
pub(super) fn pressed(ui: &egui::Ui, key: egui::Key) -> bool {
    ui.memory(|memory| memory.focused().is_none())
        && ui.input(|input| input.modifiers.is_none() && input.key_pressed(key))
}

/// Scrolls just far enough to show the part of a list between two heights.
pub(super) fn keep_in_view<R>(
    ctx: &egui::Context,
    mut list: egui::scroll_area::ScrollAreaOutput<R>,
    top: f32,
    bottom: f32,
) {
    let height = list.inner_rect.height();
    list.state.offset.y = list.state.offset.y.min(top).max(bottom - height);
    list.state.store(ctx, list.id);
    ctx.request_repaint();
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
        (true, true) => ON_SLAB,
        (true, false) => TEXT,
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), bold(13.5), color);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 30.0, height),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let hot = enabled && (response.hovered() || response.has_focus());
    let ghost = if hot { 5.0 } else { 3.0 };
    if enabled && primary {
        slab(ui, rect, ghost);
    } else {
        if hot {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, CARD_HOVER);
        }
        ui.painter().rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, if enabled { TEXT } else { MUTED }),
            egui::StrokeKind::Inside,
        );
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(2.0),
            CornerRadius::ZERO,
            Stroke::new(1.0, color),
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
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (choice, label) in choices {
            let selected = value == choice;
            let color = if selected { ON_SLAB } else { TEXT };
            let galley = ui
                .painter()
                .layout_no_wrap((*label).to_owned(), bold(13.0), color);
            let (rect, response) = ui.allocate_exact_size(
                egui::vec2(galley.size().x + 24.0, height),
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
            if selected {
                slab(ui, rect, 3.0);
            } else if response.hovered() || response.has_focus() {
                ui.painter()
                    .rect_filled(rect, CornerRadius::ZERO, CARD_HOVER);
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

/// "Off On", with the one that counts in black.
pub(super) fn switch(ui: &mut egui::Ui, label: &str, value: &mut bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(72.0, 22.0), egui::Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, *value, label)
    });
    let toggled = response.clicked();
    if toggled {
        *value = !*value;
    }
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(rect, CornerRadius::ZERO, CARD_HOVER);
    }
    let (off, on) = rect.split_left_right_at_fraction(0.5);
    for (half, text, chosen) in [(off, "Off", !*value), (on, "On", *value)] {
        if chosen {
            slab(ui, half, 2.0);
        }
        ui.painter().text(
            half.center(),
            egui::Align2::CENTER_CENTER,
            text,
            bold(12.0),
            if chosen { ON_SLAB } else { MUTED },
        );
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

pub(super) fn cover(ui: &egui::Ui, rect: egui::Rect, url: Option<String>) {
    ui.painter()
        .rect_filled(rect, CornerRadius::ZERO, CARD_RAISED);
    let icon = egui::Vec2::splat((rect.width() * 0.22).clamp(18.0, 40.0));
    match url {
        Some(url) => egui::Image::from_uri(url)
            .fit_to_exact_size(rect.size())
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
    ui.painter().rect_filled(rect, CornerRadius::ZERO, BORDER);
    let mut fill = rect;
    fill.set_width(rect.width() * fraction.clamp(0.0, 1.0));
    ui.painter().rect_filled(fill, CornerRadius::ZERO, ACCENT);
}

/// A thin line between two rows.
pub(super) fn rule(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, BORDER));
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.set_visuals_of(egui::Theme::Dark, visuals());
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.window_margin = egui::Margin::same(16);
        style.spacing.button_padding = egui::vec2(12.0, 8.0);
        style
            .text_styles
            .insert(egui::TextStyle::Heading, title(20.0));
    });
    install_fonts(ctx);
}

pub(super) fn bold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("Bold".into()))
}

/// Names and headings, in the typeface of the logo.
pub(super) fn title(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("Title".into()))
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
    fonts.font_data.insert(
        "Bodoni".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/BodoniModa.ttf")).into(),
    );
    let mut title = bold.clone();
    title.insert(0, "Bodoni".into());
    fonts
        .families
        .insert(egui::FontFamily::Name("Title".into()), title);
    fonts
        .families
        .insert(egui::FontFamily::Name("Bold".into()), bold);
    ctx.set_fonts(fonts);
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.override_text_color = Some(TEXT);
    visuals.weak_text_color = Some(MUTED);
    visuals.hyperlink_color = ACCENT;
    visuals.panel_fill = CANVAS;
    visuals.window_fill = RAISED;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = egui::Shadow {
        offset: [7, -5],
        blur: 0,
        spread: 0,
        color: SLAB,
    };
    visuals.popup_shadow = egui::Shadow {
        offset: [4, -3],
        ..visuals.window_shadow
    };
    visuals.extreme_bg_color = CARD_RAISED;
    visuals.text_edit_bg_color = Some(CARD);
    visuals.faint_bg_color = CARD_HOVER;
    visuals.selection.bg_fill = GHOST.gamma_multiply(0.6);
    visuals.selection.stroke = Stroke::new(1.0, TEXT);

    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::ZERO;
        widget.bg_stroke = Stroke::new(1.0, TEXT);
        widget.bg_fill = CARD_RAISED;
        widget.weak_bg_fill = CARD_HOVER;
        widget.fg_stroke = Stroke::new(1.0, TEXT);
        widget.expansion = 0.0;
    }
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.inactive.weak_bg_fill = CARD;
    visuals.widgets.inactive.bg_fill = MUTED;
    visuals.widgets.hovered.bg_fill = TEXT;
    visuals.widgets.active.bg_fill = ACCENT;

    visuals
}
