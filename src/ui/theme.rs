use eframe::egui::{self, Color32, CornerRadius, Stroke, Visuals};
use egui_lucide::Lucide;

pub const CANVAS: Color32 = Color32::from_rgb(0x06, 0x08, 0x08);
/// Dialogs, menus and hints, which lie on top of a page.
pub const RAISED: Color32 = Color32::from_rgb(0x0E, 0x11, 0x11);
pub const CARD: Color32 = Color32::from_rgba_premultiplied(5, 6, 6, 110);
pub const CARD_HOVER: Color32 = Color32::from_rgba_premultiplied(24, 26, 25, 26);
pub const CARD_RAISED: Color32 = Color32::from_rgb(0x23, 0x28, 0x27);
pub const BORDER: Color32 = Color32::from_rgba_premultiplied(44, 48, 46, 48);
pub const TEXT: Color32 = Color32::from_rgb(0xE9, 0xEC, 0xE9);
pub const MUTED: Color32 = Color32::from_rgb(0x9B, 0xA3, 0x9F);
/// The one lit window: only for what is happening right now.
pub const LAMP: Color32 = Color32::from_rgb(0xFF, 0xB8, 0x66);
/// What the flashlight falls on: chosen, or meant to be pressed.
pub const SLAB: Color32 = Color32::from_rgb(0xF4, 0xF7, 0xF4);
pub const SHADE: Color32 = Color32::from_rgb(0x05, 0x06, 0x06);
const GLOW: Color32 = Color32::from_rgba_premultiplied(74, 80, 77, 80);
pub const ON_SLAB: Color32 = Color32::from_rgb(0x0A, 0x0C, 0x0C);
pub const ON_SLAB_MUTED: Color32 = Color32::from_rgb(0x50, 0x57, 0x54);
pub const ERROR: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x7A);
pub const WARN: Color32 = Color32::from_rgb(0xE8, 0xC0, 0x78);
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
        Stroke::new(2.0, SLAB)
    } else {
        Stroke::new(1.0, TEXT)
    };
    let rect = field.response.rect;
    ui.painter()
        .hline(rect.x_range(), rect.bottom() - line.width / 2.0, line);
    field.inner
}

/// A white slab that shines `glow` points into the dark.
pub(super) fn slab(ui: &egui::Ui, rect: egui::Rect, glow: f32) {
    let light = egui::Shadow {
        offset: [0, 0],
        blur: (glow * 6.0) as u8,
        spread: 0,
        color: GLOW,
    };
    ui.painter().add(light.as_shape(rect, CornerRadius::ZERO));
    ui.painter().rect_filled(rect, CornerRadius::ZERO, SLAB);
}

/// A dark slab to read on.
pub(super) fn panel(ui: &egui::Ui, rect: egui::Rect) {
    ui.painter().rect_filled(rect, CornerRadius::ZERO, SHADE);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, BORDER),
        egui::StrokeKind::Inside,
    );
}

/// Text that shines like the logo.
pub(super) fn glow_text(
    ui: &egui::Ui,
    pos: egui::Pos2,
    anchor: egui::Align2,
    text: &str,
    font: egui::FontId,
) -> egui::Rect {
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font.clone(), SLAB);
    let rect = anchor.anchor_size(pos, galley.size());
    glow_galley(ui, rect.min, galley, font.size);
    rect
}

fn glow_galley(ui: &egui::Ui, pos: egui::Pos2, galley: std::sync::Arc<egui::Galley>, size: f32) {
    let faint = GLOW.gamma_multiply(0.22);
    for (reach, count) in [(size * 0.05, 6), (size * 0.12, 10)] {
        for step in 0..count {
            let angle = std::f32::consts::TAU * step as f32 / count as f32;
            let shift = egui::Vec2::angled(angle) * reach;
            ui.painter()
                .galley_with_override_text_color(pos + shift, galley.clone(), faint);
        }
    }
    ui.painter().galley(pos, galley, SLAB);
}

/// A heading that takes up one line and is cut when it is too long.
pub(super) fn heading(ui: &mut egui::Ui, text: &str, size: f32) {
    let width = ui.available_width();
    let galley = fit_line(ui, text, title(size), SLAB, width);
    let (rect, response) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, text));
    glow_galley(ui, rect.min, galley, size);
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
    if enabled && primary {
        slab(ui, rect, if hot { 5.0 } else { 2.0 });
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
            let color = if selected { SLAB } else { MUTED };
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
                let line = rect.x_range().shrink(12.0);
                ui.painter()
                    .hline(line, rect.bottom() - 4.0, Stroke::new(2.0, SLAB));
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

/// "Off On", with the one that counts lit.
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
        if chosen && *value {
            slab(ui, half, 2.0);
        } else if chosen {
            ui.painter().rect_stroke(
                half,
                CornerRadius::ZERO,
                Stroke::new(1.0, MUTED),
                egui::StrokeKind::Inside,
            );
        }
        ui.painter().text(
            half.center(),
            egui::Align2::CENTER_CENTER,
            text,
            bold(12.0),
            match (chosen, *value) {
                (true, true) => ON_SLAB,
                (true, false) => TEXT,
                _ => MUTED,
            },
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
    ui.painter().rect_filled(fill, CornerRadius::ZERO, SLAB);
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
        "Elite".into(),
        egui::FontData::from_static(include_bytes!("../../assets/fonts/SpecialElite.ttf")).into(),
    );
    let mut title = bold.clone();
    title.insert(0, "Elite".into());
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
    visuals.hyperlink_color = TEXT;
    visuals.panel_fill = CANVAS;
    visuals.window_fill = RAISED;
    visuals.window_stroke = Stroke::new(1.0, BORDER);
    visuals.window_corner_radius = CornerRadius::ZERO;
    visuals.menu_corner_radius = CornerRadius::ZERO;
    visuals.window_shadow = egui::Shadow {
        offset: [0, 0],
        blur: 40,
        spread: 8,
        color: Color32::from_black_alpha(200),
    };
    visuals.popup_shadow = visuals.window_shadow;
    visuals.extreme_bg_color = CARD_RAISED;
    visuals.text_edit_bg_color = Some(CARD);
    visuals.faint_bg_color = CARD_HOVER;
    visuals.selection.bg_fill = CARD_RAISED;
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
    visuals.widgets.active.bg_fill = SLAB;

    visuals
}
