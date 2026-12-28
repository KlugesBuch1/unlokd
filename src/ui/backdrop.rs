use eframe::egui::{
    self, Color32, Mesh, Pos2, Rect, TextureHandle, TextureId, TextureOptions, TextureWrapMode,
    pos2, vec2,
};

/// How far the flashlight reaches, in points.
const REACH: f32 = 260.0;

/// The place behind the pages, dark except where the flashlight points.
pub(super) fn paint(ui: &egui::Ui, rect: Rect, start: bool) {
    let texture = picture(ui.ctx(), "night", include_bytes!("../../art/night.jpg"));
    // Pages have text on top, so little of it shows there.
    let (dark, lit) = if start { (0.30, 0.95) } else { (0.08, 0.34) };
    let size = texture.size_vec2();
    let shown = rect.size() / (rect.size() / size).max_elem() / size;
    let uv = Rect::from_center_size(pos2(0.5, 0.5), shown);
    lit_image(ui, texture.id(), rect, uv, dark, lit);
}

/// The name on the start screen, which has to be lit to be read well.
pub(super) fn wordmark(ui: &mut egui::Ui, width: f32) {
    let texture = picture(
        ui.ctx(),
        "wordmark",
        include_bytes!("../../art/wordmark.png"),
    );
    let size = texture.size_vec2();
    let size = vec2(width, width * size.y / size.x);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Image, true, "unlokd"));
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    lit_image(ui, texture.id(), rect, whole, 0.34, 1.0);
}

/// Film grain over everything.
pub(super) fn grain(ctx: &egui::Context) {
    const SIDE: usize = 192;
    let texture = remembered(ctx, "grain", || {
        let pixels = (0..SIDE * SIDE)
            .map(|index| {
                let value = noise(index as u32);
                if value < 0.5 {
                    Color32::from_black_alpha((value * 44.0) as u8)
                } else {
                    Color32::from_white_alpha(((value - 0.5) * 20.0) as u8)
                }
            })
            .collect();
        egui::ColorImage::new([SIDE, SIDE], pixels)
    });
    let rect = ctx.content_rect();
    let uv = Rect::from_min_size(Pos2::ZERO, rect.size() / SIDE as f32);
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("grain"),
    ))
    .image(texture.id(), rect, uv, Color32::WHITE);
}

/// Where the flashlight points: it follows the pointer a little late.
pub(super) fn move_light(ctx: &egui::Context) {
    let id = egui::Id::new("flashlight");
    let rect = ctx.content_rect();
    let rest = rect.lerp_inside(vec2(0.46, 0.36));
    let target = ctx.pointer_latest_pos().unwrap_or(rest);
    let now = ctx.data(|data| data.get_temp::<Pos2>(id)).unwrap_or(rest);
    let step = 1.0 - (-9.0 * ctx.input(|input| input.stable_dt.min(0.1))).exp();
    let next = if now.distance(target) < 0.5 {
        target
    } else {
        ctx.request_repaint();
        now.lerp(target, step)
    };
    ctx.data_mut(|data| data.insert_temp(id, next));
}

fn lit_image(ui: &egui::Ui, texture: TextureId, rect: Rect, uv: Rect, dark: f32, lit: f32) {
    let id = egui::Id::new("flashlight");
    let light = ui
        .data(|data| data.get_temp::<Pos2>(id))
        .unwrap_or(rect.center());
    let cols = (rect.width() / 24.0).ceil().max(1.0) as u32;
    let rows = (rect.height() / 24.0).ceil().max(1.0) as u32;
    let mut mesh = Mesh::with_texture(texture);
    for row in 0..=rows {
        for col in 0..=cols {
            let at = vec2(col as f32 / cols as f32, row as f32 / rows as f32);
            let pos = rect.lerp_inside(at);
            let bright = egui::lerp(dark..=lit, brightness(pos.distance(light)));
            mesh.vertices.push(egui::epaint::Vertex {
                pos,
                uv: uv.lerp_inside(at),
                color: Color32::WHITE.gamma_multiply(bright),
            });
        }
    }
    for row in 0..rows {
        for col in 0..cols {
            let corner = row * (cols + 1) + col;
            mesh.add_triangle(corner, corner + 1, corner + cols + 1);
            mesh.add_triangle(corner + 1, corner + cols + 1, corner + cols + 2);
        }
    }
    ui.painter().add(mesh);
}

/// From 1 where the flashlight points to 0 far away from it.
fn brightness(distance: f32) -> f32 {
    (-(distance / REACH).powi(2)).exp()
}

fn picture(ctx: &egui::Context, name: &'static str, bytes: &[u8]) -> TextureHandle {
    remembered(ctx, name, || {
        egui_extras::image::load_image_bytes(bytes).expect("the picture is part of the program")
    })
}

fn remembered(
    ctx: &egui::Context,
    name: &'static str,
    image: impl FnOnce() -> egui::ColorImage,
) -> TextureHandle {
    let id = egui::Id::new(name);
    if let Some(texture) = ctx.data(|data| data.get_temp::<TextureHandle>(id)) {
        return texture;
    }
    let options = TextureOptions {
        wrap_mode: TextureWrapMode::Repeat,
        ..TextureOptions::LINEAR
    };
    let texture = ctx.load_texture(name, image(), options);
    ctx.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

fn noise(index: u32) -> f32 {
    let mut value = index.wrapping_mul(0x9E37_79B1);
    value = (value ^ (value >> 15)).wrapping_mul(0x2C1B_3C6D);
    value = (value ^ (value >> 12)).wrapping_mul(0x297A_2D39);
    (value ^ (value >> 15)) as f32 / u32::MAX as f32
}

#[cfg(test)]
mod tests {
    use super::{REACH, brightness};

    #[test]
    fn the_light_fades_with_distance() {
        assert_eq!(brightness(0.0), 1.0);
        assert!(brightness(REACH) < 0.5);
        assert!(brightness(REACH * 4.0) < 0.001);
    }

    #[test]
    fn the_pictures_can_be_read() {
        for bytes in [
            include_bytes!("../../art/night.jpg").as_slice(),
            include_bytes!("../../art/wordmark.png").as_slice(),
        ] {
            assert!(egui_extras::image::load_image_bytes(bytes).is_ok());
        }
    }
}
