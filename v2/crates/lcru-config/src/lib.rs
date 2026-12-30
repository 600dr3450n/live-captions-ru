//! Настройки приложения: модель, валидация, атомарное сохранение.
//!
//! Формат файла совместим с 1.0.x (settings.json, version 9):
//! неизвестные поля игнорируются, отсутствующие берут значения по умолчанию,
//! битый файл уходит в карантин рядом с исходным.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const SETTINGS_VERSION: u32 = 9;
pub const SETTINGS_FILE: &str = "settings.json";

fn eleven() -> i32 { 11 }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Appearance {
    pub font_family: String,
    pub font_size_px: i32,
    pub bold: bool,
    pub italic: bool,
    pub line_spacing: f32,
    pub letter_spacing: f32,
    pub text_color: String,
    pub text_transparency: i32,
    pub outline_enabled: bool,
    pub outline_color: String,
    pub outline_transparency: i32,
    pub outline_width: f32,
    pub tail_transparency: i32,
    pub history_transparency: i32,
    pub backdrop_enabled: bool,
    pub backdrop_color: String,
    pub backdrop_transparency: i32,
    pub corner_radius: i32,
    pub padding_x: i32,
    pub padding_y: i32,
    pub shadow: bool,
    pub shadow_size: i32,
    pub align: String,
    pub uppercase: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            font_family: "Roboto".into(),
            font_size_px: 24,
            bold: true,
            italic: false,
            line_spacing: 1.0,
            letter_spacing: 0.0,
            text_color: "#FFFFFF".into(),
            text_transparency: 0,
            outline_enabled: true,
            outline_color: "#000000".into(),
            outline_transparency: 20,
            outline_width: 1.0,
            tail_transparency: 40,
            history_transparency: 40,
            backdrop_enabled: true,
            backdrop_color: "#000000".into(),
            backdrop_transparency: 40,
            corner_radius: 6,
            padding_x: 12,
            padding_y: 12,
            shadow: false,
            shadow_size: 3,
            align: "left".into(),
            uppercase: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Geometry {
    pub position: String,
    pub x: i32,
    pub y: i32,
    pub margin: i32,
    pub monitor: i32,
    pub width_percent: i32,
    pub width_px: i32,
    pub max_lines: i32,
    pub avoid_taskbar: bool,
}

impl Default for Geometry {
    fn default() -> Self {
        Self {
            position: "bottom".into(),
            x: 440,
            y: 906,
            margin: 40,
            monitor: 0,
            width_percent: 40,
            width_px: 0,
            max_lines: 2,
            avoid_taskbar: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Behaviour {
    pub idle_clear_sec: i32,
    pub highlight_seconds: f32,
    pub autostart: bool,
    pub start_visible: bool,
}

impl Default for Behaviour {
    fn default() -> Self {
        Self {
            idle_clear_sec: 2,
            highlight_seconds: 2.0,
            autostart: false,
            start_visible: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Audio {
    pub device: String,
    pub threads: i32,
}

impl Default for Audio {
    fn default() -> Self {
        Self { device: String::new(), threads: 2 }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub appearance: Appearance,
    pub geometry: Geometry,
    pub behaviour: Behaviour,
    pub audio: Audio,
    pub version: u32,
}

impl Default for Settings {
    fn default() -> Self {
        let _ = eleven;
        Self {
            appearance: Appearance::default(),
            geometry: Geometry::default(),
            behaviour: Behaviour::default(),
            audio: Audio::default(),
            version: SETTINGS_VERSION,
        }
    }
}

fn clamp_i(v: i32, lo: i32, hi: i32) -> i32 { v.clamp(lo, hi) }
fn clamp_f(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo.max(0.0) }
}

fn colour_ok(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 7 || b.len() == 9) && b[0] == b'#' && b[1..].iter().all(|c| c.is_ascii_hexdigit())
}

impl Settings {
    /// Приводит значения к допустимым диапазонам, как это делал 1.0.x.
    pub fn validate(&mut self) {
        let a = &mut self.appearance;
        a.font_size_px = clamp_i(a.font_size_px, 10, 120);
        a.line_spacing = clamp_f(a.line_spacing, 0.8, 2.0);
        a.letter_spacing = clamp_f(a.letter_spacing, -3.0, 12.0);
        for v in [&mut a.text_transparency, &mut a.outline_transparency, &mut a.tail_transparency,
                  &mut a.history_transparency, &mut a.backdrop_transparency] {
            *v = clamp_i(*v, 0, 100);
        }
        a.outline_width = clamp_f(a.outline_width, 0.0, 12.0);
        a.corner_radius = clamp_i(a.corner_radius, 0, 60);
        a.padding_x = clamp_i(a.padding_x, 0, 200);
        a.padding_y = clamp_i(a.padding_y, 0, 200);
        a.shadow_size = clamp_i(a.shadow_size, 1, 30);
        if !matches!(a.align.as_str(), "left" | "center" | "right") {
            a.align = "center".into();
        }
        if a.font_family.trim().is_empty() {
            a.font_family = "Roboto".into();
        }
        for (field, fallback) in [(&mut a.text_color, "#FFFFFF"), (&mut a.outline_color, "#000000"),
                                  (&mut a.backdrop_color, "#000000")] {
            if !colour_ok(field) {
                *field = fallback.into();
            }
        }
        let g = &mut self.geometry;
        g.margin = clamp_i(g.margin, 0, 2000);
        g.width_percent = clamp_i(g.width_percent, 10, 100);
        g.width_px = clamp_i(g.width_px, 0, 20000);
        g.max_lines = clamp_i(g.max_lines, 1, 20);
        g.monitor = g.monitor.max(0);
        if !matches!(g.position.as_str(), "bottom" | "top" | "center" | "custom") {
            g.position = "bottom".into();
        }
        self.behaviour.idle_clear_sec = clamp_i(self.behaviour.idle_clear_sec, 0, 600);
        self.behaviour.highlight_seconds = clamp_f(self.behaviour.highlight_seconds, 0.0, 60.0);
        self.audio.threads = clamp_i(self.audio.threads, 1, 64);
        self.version = SETTINGS_VERSION;
    }

    pub fn load_or_default(path: &Path) -> Settings {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(mut s) => { s.validate(); s }
                Err(_) => {
                    let _ = std::fs::rename(path, path.with_extension("json.bad"));
                    let mut s = Settings::default();
                    s.validate();
                    s
                }
            },
            Err(_) => { let mut s = Settings::default(); s.validate(); s }
        }
    }

    /// Атомарная запись: temp рядом с файлом, затем rename.
    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        self.validate();
        if let Some(dir) = path.parent() { std::fs::create_dir_all(dir)?; }
        let tmp = path.with_extension("json.tmp");
        let body = serde_json::to_string_pretty(&self).map_err(std::io::Error::other)?;
        std::fs::write(&tmp, body)?;
        std::fs::rename(&tmp, path)
    }
}

/// Каталог данных: %LOCALAPPDATA%\\LiveCaptionsRU (Windows) или $XDG_DATA_HOME.
pub fn app_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("LOCALAPPDATA") {
        return PathBuf::from(dir).join("LiveCaptionsRU");
    }
    if let Ok(dir) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(dir).join("LiveCaptionsRU");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".local").join("share").join("LiveCaptionsRU")
}

// ---------------------------------------------------------------- пресеты ---

/// Готовая схема оформления (перенос `app/presets.py` из 1.0.2).
pub struct Preset {
    pub key: &'static str,
    pub title: &'static str,
    pub appearance: fn(&mut Appearance),
    pub geometry: fn(&mut Geometry),
}

fn p_default(a: &mut Appearance) {
    *a = Appearance {
        font_size_px: 24,
        bold: true,
        italic: false,
        uppercase: true,
        align: "left".into(),
        line_spacing: 1.0,
        letter_spacing: 0.0,
        text_color: "#FFFFFF".into(),
        text_transparency: 0,
        history_transparency: 40,
        tail_transparency: 40,
        outline_enabled: true,
        outline_width: 1.0,
        outline_color: "#000000".into(),
        outline_transparency: 20,
        backdrop_enabled: true,
        backdrop_color: "#000000".into(),
        backdrop_transparency: 40,
        padding_x: 12,
        padding_y: 12,
        corner_radius: 6,
        ..Appearance::default()
    };
}

fn g_default(g: &mut Geometry) {
    g.position = "bottom".into();
    g.width_percent = 40;
    g.width_px = 0;
    g.max_lines = 2;
}

fn p_minimal(a: &mut Appearance) {
    *a = Appearance {
        font_size_px: 12,
        bold: false,
        italic: false,
        uppercase: true,
        align: "left".into(),
        line_spacing: 1.0,
        letter_spacing: 0.0,
        text_color: "#000000".into(),
        text_transparency: 0,
        history_transparency: 0,
        tail_transparency: 0,
        outline_enabled: false,
        outline_width: 1.0,
        outline_color: "#8C8C8C".into(),
        outline_transparency: 20,
        backdrop_enabled: false,
        backdrop_color: "#FFFFFF".into(),
        backdrop_transparency: 40,
        padding_x: 2,
        padding_y: 2,
        corner_radius: 0,
        ..Appearance::default()
    };
}

fn g_minimal(g: &mut Geometry) {
    g.position = "custom".into();
    g.width_percent = 25;
    g.width_px = 0;
    g.max_lines = 1;
}

fn p_contrast(a: &mut Appearance) {
    *a = Appearance {
        font_size_px: 40,
        bold: true,
        italic: false,
        uppercase: true,
        align: "left".into(),
        line_spacing: 1.0,
        letter_spacing: 0.0,
        text_color: "#7DF9FF".into(),
        text_transparency: 0,
        history_transparency: 0,
        tail_transparency: 40,
        outline_enabled: true,
        outline_width: 2.0,
        outline_color: "#000000".into(),
        outline_transparency: 20,
        backdrop_enabled: true,
        backdrop_color: "#000000".into(),
        backdrop_transparency: 20,
        padding_x: 18,
        padding_y: 18,
        corner_radius: 9,
        ..Appearance::default()
    };
}

fn g_contrast(g: &mut Geometry) {
    g.position = "bottom".into();
    g.width_percent = 60;
    g.width_px = 0;
    g.max_lines = 2;
}

pub const PRESETS: &[Preset] = &[
    Preset { key: "default", title: "По умолчанию", appearance: p_default, geometry: g_default },
    Preset { key: "minimal", title: "Минималистичный", appearance: p_minimal, geometry: g_minimal },
    Preset { key: "contrast", title: "Крупный контрастный", appearance: p_contrast, geometry: g_contrast },
];

/// Применяет пресет по ключу, как `apply_style` в 1.0.2.
pub fn apply_preset(settings: &mut Settings, key: &str) -> bool {
    match PRESETS.iter().find(|p| p.key == key) {
        Some(preset) => {
            (preset.appearance)(&mut settings.appearance);
            (preset.geometry)(&mut settings.geometry);
            settings.validate();
            true
        }
        None => false,
    }
}

pub fn settings_path() -> PathBuf { app_data_dir().join(SETTINGS_FILE) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let mut s = Settings::default();
        let before = s.clone();
        s.validate();
        assert_eq!(s, before);
    }

    #[test]
    fn out_of_range_values_are_clamped() {
        let mut s = Settings::default();
        s.appearance.font_size_px = 500;
        s.appearance.text_color = "red".into();
        s.geometry.width_percent = 3;
        s.validate();
        assert_eq!(s.appearance.font_size_px, 120);
        assert_eq!(s.appearance.text_color, "#FFFFFF");
        assert_eq!(s.geometry.width_percent, 10);
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let text = r#"{"appearance":{"font_size_px":30,"future_field":1},"extra":true}"#;
        let s: Settings = serde_json::from_str(text).unwrap();
        assert_eq!(s.appearance.font_size_px, 30);
        assert_eq!(s.appearance.text_color, "#FFFFFF");
    }

    #[test]
    fn presets_match_1_0_2() {
        let mut s = Settings::default();
        assert!(apply_preset(&mut s, "minimal"));
        assert_eq!(s.appearance.font_size_px, 12);
        assert_eq!(s.appearance.text_color, "#000000");
        assert!(!s.appearance.backdrop_enabled);
        assert_eq!(s.geometry.position, "custom");
        assert_eq!(s.geometry.width_percent, 25);
        assert_eq!(s.geometry.max_lines, 1);

        assert!(apply_preset(&mut s, "contrast"));
        assert_eq!(s.appearance.font_size_px, 40);
        assert_eq!(s.appearance.text_color, "#7DF9FF");
        assert_eq!(s.appearance.outline_width, 2.0);
        assert_eq!(s.geometry.width_percent, 60);

        assert!(apply_preset(&mut s, "default"));
        assert_eq!(s.appearance.font_size_px, 24);
        assert_eq!(s.appearance.corner_radius, 6);
        assert_eq!(s.geometry.position, "bottom");

        assert!(!apply_preset(&mut s, "нет-такого"));
    }

    #[test]
    fn roundtrip_and_quarantine() {
        let dir = std::env::temp_dir().join("lcru-config-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.json");
        let mut s = Settings::default();
        s.appearance.font_size_px = 40;
        s.save(&path).unwrap();
        let loaded = Settings::load_or_default(&path);
        assert_eq!(loaded.appearance.font_size_px, 40);

        std::fs::write(&path, "{ broken json").unwrap();
        let loaded = Settings::load_or_default(&path);
        assert_eq!(loaded.appearance.font_size_px, 24);
        assert!(path.with_extension("json.bad").exists());
    }
}
