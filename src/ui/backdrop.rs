use eframe::egui::{
    self, Color32, Rect, TextureHandle, TextureOptions, TextureWrapMode, pos2, vec2,
};

use super::theme::{CANVAS, MIST};

// What a PS2 draws to, so it looks as soft when it fills the window.
const WIDTH: usize = 640;
const HEIGHT: usize = 448;

/// Mist behind the page, with a second bank of it drifting past.
pub(super) fn paint(ui: &egui::Ui, rect: Rect) {
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    let still = texture(ui.ctx(), "mist", TextureWrapMode::ClampToEdge, mist);
    ui.painter().image(still, rect, whole, Color32::WHITE);

    let (time, focused) = ui.input(|input| (input.time, input.focused));
    let drift = texture(ui.ctx(), "drift", TextureWrapMode::MirroredRepeat, drift);
    // Two, because the texture comes back mirrored.
    let left = (time * 0.012 % 2.0) as f32;
    let uv = Rect::from_min_size(pos2(left, 0.0), vec2(0.8, 1.0));
    ui.painter().image(drift, rect, uv, Color32::WHITE);
    if focused {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(50));
    }
}

/// The lines of an old television, over everything.
pub(super) fn scanlines(ctx: &egui::Context) {
    let rect = ctx.content_rect();
    let lines = texture(ctx, "scanlines", TextureWrapMode::Repeat, || {
        let clear = Color32::TRANSPARENT;
        let dark = Color32::from_black_alpha(34);
        egui::ColorImage::new([1, 4], vec![clear, clear, dark, dark])
    });
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, rect.height() / 4.0));
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("scanlines"),
    ))
    .image(lines, rect, uv, Color32::WHITE);
}

fn texture(
    ctx: &egui::Context,
    name: &'static str,
    wrap_mode: TextureWrapMode,
    image: fn() -> egui::ColorImage,
) -> egui::TextureId {
    let id = egui::Id::new(name);
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture.id();
    }
    let options = TextureOptions {
        wrap_mode,
        ..TextureOptions::LINEAR
    };
    let texture = ctx.load_texture(name, image(), options);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture.id()
}

fn mist() -> egui::ColorImage {
    each_pixel(|u, v| {
        let bank = smooth(0.3, 0.85, layered(u * 2.4, v * 5.0));
        let edge = (vec2(u - 0.5, v - 0.5).length() * 1.4).min(1.0);
        let light = 1.0 - 0.5 * edge * edge * edge;
        // A little of the logo's red lies on the floor.
        let red = 16.0 * v * v * (0.4 + bank);
        let grain = (hash((u * 9e3) as i32, (v * 9e3) as i32) - 0.5) * 6.0;
        let channel = |dark: u8, mist: u8, more: f32| {
            let color = egui::lerp(dark as f32..=mist as f32, bank * 0.6) + more;
            (color * light + grain).clamp(0.0, 255.0) as u8
        };
        Color32::from_rgb(
            channel(CANVAS.r(), MIST.r(), red),
            channel(CANVAS.g(), MIST.g(), 0.0),
            channel(CANVAS.b(), MIST.b(), 0.0),
        )
    })
}

fn drift() -> egui::ColorImage {
    each_pixel(|u, v| {
        let bank = smooth(0.42, 0.85, layered(u * 3.0 + 70.0, v * 5.0 + 20.0));
        Color32::from_rgba_unmultiplied(MIST.r(), MIST.g(), MIST.b(), (bank * 130.0) as u8)
    })
}

fn each_pixel(color: impl Fn(f32, f32) -> Color32) -> egui::ColorImage {
    let pixels = (0..WIDTH * HEIGHT)
        .map(|index| {
            let (x, y) = (index % WIDTH, index / WIDTH);
            color(x as f32 / WIDTH as f32, y as f32 / HEIGHT as f32)
        })
        .collect();
    egui::ColorImage::new([WIDTH, HEIGHT], pixels)
}

fn smooth(low: f32, high: f32, value: f32) -> f32 {
    let t = ((value - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn layered(x: f32, y: f32) -> f32 {
    let (mut sum, mut size, mut scale) = (0.0, 0.5, 1.0);
    for _ in 0..5 {
        sum += size * noise(x * scale, y * scale);
        size *= 0.5;
        scale *= 2.0;
    }
    sum
}

fn noise(x: f32, y: f32) -> f32 {
    let (left, top) = (x.floor(), y.floor());
    let (u, v) = (smooth(0.0, 1.0, x - left), smooth(0.0, 1.0, y - top));
    let (left, top) = (left as i32, top as i32);
    egui::lerp(
        egui::lerp(hash(left, top)..=hash(left + 1, top), u)
            ..=egui::lerp(hash(left, top + 1)..=hash(left + 1, top + 1), u),
        v,
    )
}

fn hash(x: i32, y: i32) -> f32 {
    let mut value = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    value = (value ^ (value >> 15)).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ (value >> 12)).wrapping_mul(0x297A_2D39);
    (value ^ (value >> 15)) as f32 / u32::MAX as f32
}
