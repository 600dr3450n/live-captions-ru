//! Отрисовка оверлея субтитров: подложка со скруглением и текст с обводкой.
//!
//! Слои текста, как в 1.0.2: готовые слова тусклее (history_transparency),
//! текущее предложение ярче, потоковый хвост тусклее (tail_transparency).
//! Обводки текста в egui 0.38 нет, поэтому она делается несколькими проходами
//! глифа по окружности радиуса толщины, а основной текст рисуется поверх.

use crate::caption::Caption;
use eframe::egui::{self, Color32, FontFamily, FontId};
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

fn with_layer(rgba: Color32, layer_pct: i32) -> Color32 {
    let a = rgba.a() as f32 * (100 - layer_pct.clamp(0, 100)) as f32 / 100.0;
    Color32::from_rgba_unmultiplied(rgba.r(), rgba.g(), rgba.b(), a.round() as u8)
}

pub fn draw_overlay(ui: &mut egui::Ui, settings: &Settings, caption: &Caption) {
    let a = &settings.appearance;
    let outer = ui.max_rect();
    // под тень окно отводит поля: сама плашка уже, а тень выходит за её край
    let shadow = if a.shadow { a.shadow_size.clamp(1, 30) as f32 } else { 0.0 };
    let rect = outer.shrink(shadow);

    if shadow > 0.0 {
        let radius = egui::CornerRadius::same(a.corner_radius.clamp(0, 60) as u8);
        let steps = shadow as i32;
        for i in (1..=steps).rev() {
            let grow = i as f32;
            let alpha = (90.0 / (i as f32 + 1.0)) as u8;
            let shadow_rect = rect.expand(grow).translate(egui::vec2(0.0, grow * 0.35));
            ui.painter().rect_filled(shadow_rect, radius, Color32::from_black_alpha(alpha));
        }
    }

    if a.backdrop_enabled {
        let bg = parse_hex(&a.backdrop_color, a.backdrop_transparency);
        let radius = egui::CornerRadius::same(a.corner_radius.clamp(0, 60) as u8);
        ui.painter().rect_filled(rect, radius, bg);
    }

    if caption.is_empty() {
        return;
    }

    let size = a.font_size_px.clamp(10, 120) as f32;
    // полужирное начертание — отдельное семейство шрифта (Roboto-Bold)
    let family = match (a.bold, a.italic) {
        (true, true) => FontFamily::Name("bold-italic".into()),
        (true, false) => FontFamily::Name("bold".into()),
        (false, true) => FontFamily::Name("italic".into()),
        (false, false) => FontFamily::Proportional,
    };
    let font_id = FontId::new(size, family);

    let base = parse_hex(&a.text_color, a.text_transparency);
    let history = with_layer(base, a.history_transparency);
    let tail_colour = with_layer(base, a.tail_transparency);

    // слово остаётся ярким, пока не прошло highlight_seconds с его появления
    let keep = settings.behaviour.highlight_seconds.max(0.0);

    let pad_x = a.padding_x.max(0) as f32;
    let pad_y = a.padding_y.max(0) as f32;
    let wrap_width = (rect.width() - 2.0 * pad_x).max(40.0);
    let max_lines = settings.geometry.max_lines.clamp(1, 20) as usize;

    // слова в порядке вывода со своим цветом: неподтверждённый хвост тусклее,
    // остальные яркие, пока слово свежее, и потом уходят в историю
    let mut items: Vec<(String, Color32)> = Vec::new();
    let committed_len = caption.committed.len();
    let tail_start = committed_len + caption.open.len();
    let all: Vec<&lcru_engine::Word> = caption
        .committed
        .iter()
        .chain(caption.open.iter())
        .chain(caption.tail.iter())
        .collect();
    for (i, w) in all.iter().enumerate() {
        let colour = if i >= tail_start {
            tail_colour
        } else if caption.age(i).map(|age| age <= keep).unwrap_or(true) {
            base
        } else {
            history
        };
        items.push((w.text.clone(), colour));
    }

    let show = |text: &String| -> String {
        if a.uppercase { text.to_uppercase() } else { text.clone() }
    };

    let halign = match a.align.as_str() {
        "center" => egui::Align::Center,
        "right" => egui::Align::RIGHT,
        _ => egui::Align::LEFT,
    };
    let build = |slice: &[(String, Color32)], colour_override: Option<Color32>| -> egui::text::LayoutJob {
        let mut job = egui::text::LayoutJob::default();
        job.wrap.max_width = wrap_width;
        job.halign = halign;
        for (text, colour) in slice {
            let colour = colour_override.unwrap_or(*colour);
            let fmt = |c: Color32| egui::TextFormat {
                font_id: font_id.clone(),
                color: c,
                extra_letter_spacing: a.letter_spacing,
                line_height: Some(size * a.line_spacing.max(0.8)),
                ..Default::default()
            };
            job.append(&show(text), 0.0, fmt(colour));
            job.append(" ", 0.0, fmt(colour));
        }
        job
    };

    // отрезаем начало, пока текст не влезет в max_lines
    let mut start = 0usize;
    let mut galley = ui.painter().layout_job(build(&items, None));
    while galley.rows.len() > max_lines && start + 1 < items.len() {
        start += 1;
        galley = ui.painter().layout_job(build(&items[start..], None));
    }

    let origin = egui::pos2(
        match a.align.as_str() {
            "center" => rect.center().x,
            "right" => rect.right() - pad_x,
            _ => rect.left() + pad_x,
        },
        rect.top() + pad_y,
    );

    if a.outline_enabled && a.outline_width > 0.0 {
        let outline_colour = parse_hex(&a.outline_color, a.outline_transparency);
        let r = a.outline_width.clamp(0.0, 8.0);
        let steps = 12usize;
        let outline_galley = ui.painter().layout_job(build(&items[start..], Some(outline_colour)));
        for i in 0..steps {
            let ang = std::f32::consts::TAU * (i as f32) / (steps as f32);
            let off = egui::vec2(ang.cos() * r, ang.sin() * r);
            ui.painter().galley(origin + off, outline_galley.clone(), outline_colour);
        }
    }

    ui.painter().galley(origin, galley, base);
}
