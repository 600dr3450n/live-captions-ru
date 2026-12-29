//! Отрисовка оверлея субтитров: подложка со скруглением и текст с обводкой.
//!
//! В egui 0.38 у текста нет штриховой обводки, поэтому обводка делается
//! несколькими проходами глифа по окружности радиуса толщины, а основной
//! текст рисуется поверх. Для толщины до 3 px разница с настоящим контуром
//! не видна; на больших значениях контур скругляется - это известное место.

use eframe::egui::{self, Color32, FontId};
use lcru_config::Settings;

fn parse_hex(hex: &str, alpha_pct: i32) -> Color32 {
    let b = hex.as_bytes();
    let (r, g, bl) = if b.len() >= 7 {
        let p = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).unwrap_or(255);
        (p(1), p(3), p(5))
    } else {
        (255, 255, 255)
    };
    let a = ((100 - alpha_pct.clamp(0, 100)) as f32 * 2.55).round() as u8;
    Color32::from_rgba_unmultiplied(r, g, bl, a)
}

pub fn draw_overlay(ui: &mut egui::Ui, settings: &Settings, text: &str) {
    let a = &settings.appearance;
    let rect = ui.max_rect();

    if a.backdrop_enabled {
        let bg = parse_hex(&a.backdrop_color, a.backdrop_transparency);
        let radius = egui::CornerRadius::same(a.corner_radius.clamp(0, 60) as u8);
        ui.painter().rect_filled(rect, radius, bg);
    }

    let shown = if a.uppercase { text.to_uppercase() } else { text.to_string() };
    let size = a.font_size_px.clamp(10, 120) as f32;
    let font_id = FontId::new(size, egui::FontFamily::Proportional);
    let colour = parse_hex(&a.text_color, a.text_transparency);
    let pad_x = a.padding_x.max(0) as f32;
    let pad_y = a.padding_y.max(0) as f32;
    let wrap_width = (rect.width() - 2.0 * pad_x).max(40.0);

    let make_job = |colour: Color32| {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap_width;
        job.append(
            &shown,
            0.0,
            egui::TextFormat { font_id: font_id.clone(), color: colour, ..Default::default() },
        );
        job
    };

    let origin = rect.left_top() + egui::vec2(pad_x, pad_y);

    if a.outline_enabled && a.outline_width > 0.0 {
        let outline_colour = parse_hex(&a.outline_color, a.outline_transparency);
        let r = a.outline_width.clamp(0.0, 8.0);
        let steps = 12usize;
        let galley_outline = ui.painter().layout_job(make_job(outline_colour));
        for i in 0..steps {
            let ang = std::f32::consts::TAU * (i as f32) / (steps as f32);
            let off = egui::vec2(ang.cos() * r, ang.sin() * r);
            ui.painter().galley(origin + off, galley_outline.clone(), outline_colour);
        }
    }

    let galley = ui.painter().layout_job(make_job(colour));
    ui.painter().galley(origin, galley, colour);
}
