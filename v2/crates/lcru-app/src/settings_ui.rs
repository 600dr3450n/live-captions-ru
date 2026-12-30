//! Окно настроек: три страницы, как в 1.0.2 (Общие, Внешний вид, О приложении).

use crate::geometry::MonitorInfo;
use eframe::egui;
use lcru_config::{Settings, apply_preset, PRESETS};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const SUPPORT_URL: &str = "https://github.com/600dr3450n/live-captions-ru";
pub const TIP_URL: &str = "https://pay.cloudtips.ru/p/318e1bac";
pub const APP_TITLE: &str = "Live Captions RU";

/// Что пользователь попросил сделать через окно настроек.
#[derive(Default)]
pub struct UiRequests {
    pub changed: bool,
    pub save: bool,
    pub reset: bool,
    pub open_log: bool,
    pub close: bool,
    /// «Запомнить положение окна»: главное окно снимет свою позицию и запишет как своё место
    pub remember_position: bool,
}

pub struct SettingsUi {
    pub open: bool,
    pub page: usize,
    pub edit_position: bool,
    pub devices: Vec<String>,
    pub monitors: Vec<MonitorInfo>,
    pub devices_loaded: bool,
}

impl Default for SettingsUi {
    fn default() -> Self {
        Self {
            open: false,
            page: 0,
            edit_position: false,
            devices: Vec::new(),
            monitors: Vec::new(),
            devices_loaded: false,
        }
    }
}

fn colour_edit(ui: &mut egui::Ui, label: &str, value: &mut String, changed: &mut bool) {
    ui.horizontal(|ui| {
        ui.label(label);
        // простая правка #RRGGBB текстом: палитра цветов тут не нужна
        let resp = ui.add(egui::TextEdit::singleline(value).desired_width(90.0));
        if resp.changed() {
            *changed = true;
        }
        if let Some(c) = parse_hex(value) {
            let (r, g, b) = c;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(ui.cursor().min, egui::vec2(18.0, 18.0)),
                3.0,
                egui::Color32::from_rgb(r, g, b),
            );
            ui.advance_cursor_after_rect(egui::Rect::from_min_size(ui.cursor().min, egui::vec2(18.0, 18.0)));
        }
    });
}

fn parse_hex(s: &str) -> Option<(u8, u8, u8)> {
    let b = s.as_bytes();
    if b.len() < 7 || b[0] != b'#' {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    Some((p(1)?, p(3)?, p(5)?))
}

impl SettingsUi {
    /// Рисует страницу настроек в переданном ui (окно своё, отдельный viewport).
    pub fn draw_page(&mut self, ui: &mut egui::Ui, settings: &mut Settings, status: &str) -> UiRequests {
        let mut req = UiRequests::default();
        if !self.devices_loaded {
            self.devices_loaded = true;
            self.monitors = crate::geometry::monitors();
            self.devices = lcru_audio::list_devices();
        }
        ui.label(format!("состояние: {status}"));
        ui.separator();

        ui.horizontal(|ui| {
            for (i, title) in ["Общие", "Внешний вид", "О приложении"].iter().enumerate() {
                if ui.selectable_label(self.page == i, *title).clicked() {
                    self.page = i;
                }
            }
        });
        ui.separator();

        egui::ScrollArea::vertical().max_height(ui.available_height() - 44.0).show(ui, |ui| match self.page {
            0 => self.general_page(ui, settings, &mut req),
            1 => self.appearance_page(ui, settings, &mut req),
            _ => self.about_page(ui),
        });

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Сохранить").clicked() {
                req.save = true;
            }
            if ui.button("Отмена").clicked() {
                req.close = true;
            }
        });
        req
    }

    fn general_page(&mut self, ui: &mut egui::Ui, s: &mut Settings, req: &mut UiRequests) {
        ui.heading("Запуск приложения");
        if ui
            .checkbox(&mut s.behaviour.autostart, "Запускать при входе в систему")
            .on_hover_text("Добавляет программу в автозагрузку Windows")
            .changed()
        {
            req.changed = true;
        }
        if ui
            .checkbox(&mut s.behaviour.start_visible, "Включать субтитры при запуске")
            .changed()
        {
            req.changed = true;
        }

        ui.add_space(10.0);
        ui.heading("Звук и экран");

        ui.horizontal(|ui| {
            ui.label("Устройство вывода");
            let current = if s.audio.device.is_empty() {
                "По умолчанию".to_string()
            } else {
                s.audio.device.clone()
            };
            egui::ComboBox::from_id_salt("device")
                .selected_text(current)
                .width(280.0)
                .show_ui(ui, |ui| {
                    if ui.selectable_value(&mut s.audio.device, String::new(), "По умолчанию").changed() {
                        req.changed = true;
                    }
                    for d in self.devices.clone() {
                        if ui.selectable_value(&mut s.audio.device, d.clone(), &d).changed() {
                            req.changed = true;
                        }
                    }
                });
        });

        ui.horizontal(|ui| {
            ui.label("Экран");
            let names: Vec<String> = self
                .monitors
                .iter()
                .enumerate()
                .map(|(i, m)| {
                    let short = m.name.rsplit('\\').next().unwrap_or(&m.name);
                    format!("{i}. {short} ({}x{}){}", m.w, m.h, if m.primary { " основной" } else { "" })
                })
                .collect();
            let current = names
                .get(s.geometry.monitor.max(0) as usize)
                .cloned()
                .unwrap_or_else(|| "0".into());
            egui::ComboBox::from_id_salt("monitor")
                .selected_text(current)
                .width(280.0)
                .show_ui(ui, |ui| {
                    for (i, name) in names.iter().enumerate() {
                        if ui
                            .selectable_value(&mut s.geometry.monitor, i as i32, name)
                            .changed()
                        {
                            req.changed = true;
                        }
                    }
                });
        });

        ui.add_space(10.0);
        ui.heading("Служебные действия");
        if ui.button("Открыть журнал событий").clicked() {
            req.open_log = true;
        }
        if ui.button("Сбросить настройки по умолчанию").clicked() {
            req.reset = true;
        }
    }

    fn appearance_page(&mut self, ui: &mut egui::Ui, s: &mut Settings, req: &mut UiRequests) {
        ui.heading("Готовые стили оформления");
        ui.horizontal(|ui| {
            for p in PRESETS {
                if ui.button(p.title).clicked() {
                    let key = p.key;
                    apply_preset(s, key);
                    req.changed = true;
                }
            }
        });

        ui.add_space(10.0);
        ui.heading("Расположение и размер");
        ui.horizontal(|ui| {
            ui.label("Расположение");
            let titles = [("bottom", "Снизу"), ("center", "По центру"), ("top", "Сверху"), ("custom", "Своё место")];
            let current = titles
                .iter()
                .find(|(k, _)| *k == s.geometry.position)
                .map(|(_, t)| *t)
                .unwrap_or("Снизу");
            egui::ComboBox::from_id_salt("position")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    for (k, t) in titles {
                        if ui.selectable_value(&mut s.geometry.position, k.to_string(), t).changed() {
                            req.changed = true;
                        }
                    }
                });
        });
        req.changed |= ui
            .add(egui::Slider::new(&mut s.geometry.width_percent, 10..=100).text("Ширина, % экрана"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.geometry.width_px, 0..=3000).text("Ширина, px (0 = проценты)"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.geometry.max_lines, 1..=10).text("Количество строк"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.geometry.margin, 0..=600).text("Отступ от края, px"))
            .changed();
        req.changed |= ui
            .checkbox(&mut s.geometry.avoid_taskbar, "Не залезать на панель задач")
            .changed();
        if ui
            .button("Запомнить положение окна")
            .on_hover_text("Ставит плашку туда, где она сейчас, и запоминает это место")
            .clicked()
        {
            req.remember_position = true;
        }
        {
            let mut edit = self.edit_position;
            if ui
                .checkbox(&mut edit, "Перетаскивать плашку мышью")
                .on_hover_text("Плашка перестаёт быть сквозной, её можно двигать мышью; место запомнится")
                .changed()
            {
                self.edit_position = edit;
                req.remember_position = true;
            }
        }

        ui.add_space(10.0);
        ui.heading("Анимация");
        req.changed |= ui
            .add(egui::Slider::new(&mut s.behaviour.highlight_seconds, 0.0..=10.0).text("Подсветка активного текста, с"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.behaviour.idle_clear_sec, 0..=30).text("Задержка очистки при паузе, с"))
            .changed();

        ui.add_space(10.0);
        ui.heading("Текст");
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.font_size_px, 10..=120).text("Размер, px"))
            .changed();
        ui.horizontal(|ui| {
            req.changed |= ui.checkbox(&mut s.appearance.bold, "Полужирный").changed();
            req.changed |= ui.checkbox(&mut s.appearance.italic, "Курсив").changed();
            req.changed |= ui.checkbox(&mut s.appearance.uppercase, "ЗАГЛАВНЫЕ").changed();
        });
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.line_spacing, 0.8..=2.0).text("Межстрочный интервал"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.letter_spacing, -3.0..=12.0).text("Межсимвольный интервал, px"))
            .changed();
        ui.horizontal(|ui| {
            ui.label("Выравнивание");
            let titles = [("left", "Слева"), ("center", "По центру"), ("right", "Справа")];
            let current = titles.iter().find(|(k, _)| *k == s.appearance.align).map(|(_, t)| *t).unwrap_or("Слева");
            egui::ComboBox::from_id_salt("align").selected_text(current).show_ui(ui, |ui| {
                for (k, t) in titles {
                    if ui.selectable_value(&mut s.appearance.align, k.to_string(), t).changed() {
                        req.changed = true;
                    }
                }
            });
        });
        colour_edit(ui, "Цвет текста", &mut s.appearance.text_color, &mut req.changed);

        ui.add_space(10.0);
        ui.heading("Прозрачность текста");
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.history_transparency, 0..=100).text("Предыдущий"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.text_transparency, 0..=100).text("Активный"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.tail_transparency, 0..=100).text("Неподтверждённый"))
            .changed();

        ui.add_space(10.0);
        ui.heading("Обводка текста");
        req.changed |= ui.checkbox(&mut s.appearance.outline_enabled, "Включить").changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.outline_width, 0.0..=8.0).text("Толщина, px"))
            .changed();
        colour_edit(ui, "Цвет обводки", &mut s.appearance.outline_color, &mut req.changed);
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.outline_transparency, 0..=100).text("Прозрачность обводки"))
            .changed();

        ui.add_space(10.0);
        ui.heading("Фон и отступы");
        req.changed |= ui.checkbox(&mut s.appearance.backdrop_enabled, "Включить").changed();
        colour_edit(ui, "Цвет фона", &mut s.appearance.backdrop_color, &mut req.changed);
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.backdrop_transparency, 0..=100).text("Прозрачность фона"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.padding_x, 0..=80).text("Отступ по горизонтали, px"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.padding_y, 0..=80).text("Отступ по вертикали, px"))
            .changed();
        req.changed |= ui
            .add(egui::Slider::new(&mut s.appearance.corner_radius, 0..=60).text("Скругление углов, px"))
            .changed();
    }

    fn about_page(&self, ui: &mut egui::Ui) {
        ui.heading(format!("{APP_TITLE} {APP_VERSION}"));
        ui.label("Субтитры к системному звуку: распознаёт речь на слух и показывает текст поверх всех окон.");
        ui.add_space(8.0);
        ui.label("Распознавание: TinyASR (Apache-2.0). Отрисовка: egui.");
        ui.add_space(8.0);
        ui.hyperlink_to("Исходники и релизы", SUPPORT_URL);
        ui.add_space(12.0);
        ui.heading("Сообщение от автора");
        ui.label(
            "Здравствуйте! Я 600D R3450N, автор этой программы. \
             Она бесплатная; если она вам помогает, можно поддержать разработку.",
        );
        ui.add_space(6.0);
        ui.hyperlink_to("Поддержать автора", TIP_URL);
    }
}

/// Общее состояние окна настроек: им пользуются и главное окно, и отдельный viewport.
pub struct SettingsShared {
    pub settings: Settings,
    pub path: PathBuf,
    pub status: String,
    pub ui: SettingsUi,
    pub open: bool,
    pub geometry_dirty: bool,
    pub remember_position: bool,
    /// режим перетаскивания плашки мышью
    pub edit_position: bool,
}

impl SettingsShared {
    pub fn new(settings: Settings, path: PathBuf) -> Arc<Mutex<Self>> {
        Arc::new(Mutex::new(Self {
            settings,
            path,
            status: String::new(),
            ui: SettingsUi::default(),
            open: false,
            geometry_dirty: false,
            remember_position: false,
            edit_position: false,
        }))
    }
}

/// Показывает окно настроек отдельным нативным окном (deferred viewport).
pub fn spawn_viewport(ctx: &egui::Context, shared: Arc<Mutex<SettingsShared>>) {
    let id = egui::ViewportId::from_hash_of("lcru-settings");
    let builder = egui::ViewportBuilder::default()
        .with_title(format!("{APP_TITLE} — настройки"))
        .with_inner_size([560.0, 680.0])
        .with_min_inner_size([480.0, 420.0]);
    let handle = shared.clone();
    ctx.show_viewport_deferred(id, builder, move |ui, _class| {
        if ui.input(|i| i.viewport().close_requested()) {
            shared.lock().unwrap().open = false;
        }
        let mut st = shared.lock().unwrap();
        let SettingsShared { settings, path, status, ui: sui, geometry_dirty, open, remember_position, edit_position: _ } = &mut *st;
        // панель со штатной светлой заливкой: прозрачного фона у окна нет
        let fill = ui.visuals().panel_fill;
        let req = egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(fill).inner_margin(10.0))
            .show(ui, |ui| sui.draw_page(ui, settings, status))
            .inner;
        if req.save {
            match settings.save(path) {
                Ok(()) => tracing::info!("настройки сохранены: {}", path.display()),
                Err(e) => tracing::error!("не удалось сохранить настройки: {e}"),
            }
        }
        if req.reset {
            let behaviour = settings.behaviour.clone();
            *settings = Settings::default();
            settings.behaviour = behaviour;
            *geometry_dirty = true;
            sui.devices_loaded = false;
        }
        if req.open_log {
            let dir = lcru_config::app_data_dir();
            #[cfg(windows)]
            let _ = std::process::Command::new("notepad").arg(dir).spawn();
            #[cfg(not(windows))]
            let _ = dir;
        }
        if req.remember_position {
            *remember_position = true;
        }
        if req.changed {
            *geometry_dirty = true;
            #[cfg(windows)]
            {
                let exe = std::env::current_exe().unwrap_or_default();
                crate::win::set_autostart(settings.behaviour.autostart, &exe);
            }
        }
        if req.close {
            *open = false;
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
        drop(st);
        let _ = handle;
    });
}
