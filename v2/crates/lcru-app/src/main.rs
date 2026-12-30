mod caption;
mod geometry;
mod overlay;
mod settings_ui;
#[cfg(windows)]
mod win;

use caption::Caption;
use eframe::egui;
use lcru_config::{Settings, settings_path};
use lcru_engine::Recognizer;
use settings_ui::{SettingsShared, spawn_viewport};
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

/// Каталог с моделями: переменная LCRU_MODELS, иначе `models` рядом с exe.
fn models_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("LCRU_MODELS") {
        return PathBuf::from(dir);
    }
    let mut dir = std::env::current_exe().unwrap_or_default();
    dir.pop();
    dir.join("models")
}

fn init_logging() {
    use tracing_subscriber::prelude::*;
    let dir = lcru_config::app_data_dir();
    let _ = std::fs::create_dir_all(&dir);
    // как в 1.0.2: один файл app.log в каталоге данных (установщик его же и удаляет)
    let (nb, guard) = tracing_appender::non_blocking(tracing_appender::rolling::never(&dir, "app.log"));
    Box::leak(Box::new(guard));
    let writer = Some(nb);
    let filter = || {
        tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into())
    };
    let _ = match writer {
        Some(w) => tracing_subscriber::registry()
            .with(filter())
            .with(tracing_subscriber::fmt::layer().with_ansi(false))
            .with(tracing_subscriber::fmt::layer().with_writer(w).with_ansi(false))
            .try_init(),
        None => tracing_subscriber::registry()
            .with(filter())
            .with(tracing_subscriber::fmt::layer().with_ansi(false))
            .try_init(),
    };
}

/// Шрифты из `assets/fonts`: Roboto (обычный) и полужирный отдельным семейством.
fn install_fonts(ctx: &egui::Context) {
    let mut dir = std::env::current_exe().unwrap_or_default();
    dir.pop();
    dir.push("assets");
    dir.push("fonts");
    let read = |name: &str| std::fs::read(dir.join(name)).ok();

    let mut fonts = egui::FontDefinitions::default();
    let mut any = false;
    if let Some(bytes) = read("Roboto-Regular.ttf") {
        fonts.font_data.insert("roboto".into(), egui::FontData::from_owned(bytes).into());
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .insert(0, "roboto".into());
        any = true;
    }
    let mut add = |name: &str, file: &str, family: &str| {
        if let Some(bytes) = read(file) {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes).into());
            fonts.families.insert(
                egui::FontFamily::Name(family.into()),
                vec![name.into(), "roboto".into()],
            );
            true
        } else {
            false
        }
    };
    any |= add("roboto-bold", "Roboto-Bold.ttf", "bold");
    any |= add("roboto-italic", "Roboto-Italic.ttf", "italic");
    any |= add("roboto-bold-italic", "Roboto-BoldItalic.ttf", "bold-italic");
    if any {
        ctx.set_fonts(fonts);
    }
}

struct App {
    visible: bool,
    settings: Arc<Mutex<SettingsShared>>,
    caption: Arc<Mutex<Caption>>,
    #[allow(dead_code)]
    audio_tx: Option<mpsc::SyncSender<Vec<f32>>>,
    geometry_dirty: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, settings: Settings, path: PathBuf) -> Self {
        // окно настроек — обычный светлый диалог, как в 1.0.2; оверлей рисуется своими цветами
        cc.egui_ctx.set_theme(egui::ThemePreference::Light);
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        install_fonts(&cc.egui_ctx);

        let settings_shared = SettingsShared::new(settings.clone(), path);
        let caption = Arc::new(Mutex::new(Caption::default()));
        let ctx = cc.egui_ctx.clone();
        let caption_engine = caption.clone();
        let models = models_dir();
        let threads = settings.audio.threads.max(1) as usize;

        // ограниченный канал: 120 блоков по 100 мс = 12 секунд очереди
        let (tx, rx) = mpsc::sync_channel::<Vec<f32>>(120);
        std::thread::Builder::new()
            .name("lcru-engine".into())
            .spawn(move || {
                let mut recognizer = match Recognizer::new(&models, lcru_engine::DEFAULT_LANG, threads) {
                    Ok(r) => {
                        tracing::info!("движок загружен, модели: {}", models.display());
                        r
                    }
                    Err(e) => {
                        tracing::error!("движок не запущен: {e}");
                        return;
                    }
                };
                for chunk in rx {
                    if recognizer.push(&chunk) {
                        let mut c = caption_engine.lock().unwrap();
                        c.update(
                            recognizer.committed().to_vec(),
                            recognizer.open().to_vec(),
                            recognizer.tail().to_vec(),
                        );
                        drop(c);
                        ctx.request_repaint();
                    }
                }
            })
            .ok();

        let status = match lcru_audio::start_capture(settings.audio.device.clone(), tx.clone()) {
            Ok(_handle) => {
                tracing::info!("захват звука запущен");
                String::from("слушаю")
            }
            Err(e) => {
                tracing::error!("захват не запущен: {e}");
                e
            }
        };
        {
            let mut st = settings_shared.lock().unwrap();
            st.status = status;
            st.open = std::env::var("LCRU_OPEN_SETTINGS").is_ok();
        }

        let visible = settings.behaviour.start_visible || std::env::var("LCRU_SHOW").is_ok();
        Self { visible, settings: settings_shared, caption, audio_tx: Some(tx), geometry_dirty: true }
    }

    fn apply_geometry(&mut self, ctx: &egui::Context) {
        let settings = self.settings.lock().unwrap().settings.clone();
        let monitors = geometry::monitors();
        let p = geometry::place(&settings, &monitors);
        let ppp = ctx.pixels_per_point().max(0.1);
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
            p.x as f32 / ppp,
            p.y as f32 / ppp,
        )));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
            p.w as f32 / ppp,
            p.h as f32 / ppp,
        )));
        self.geometry_dirty = false;
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(not(windows))]
        let _ = &frame;

        #[cfg(windows)]
        {
            use std::sync::atomic::Ordering;
            let action = win::TRAY_ACTION.swap(win::ACTION_NONE, Ordering::Relaxed);
            match action {
                win::ACTION_TOGGLE_VISIBLE => {
                    self.visible = !self.visible;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.visible));
                }
                win::ACTION_SETTINGS => {
                    self.settings.lock().unwrap().open = true;
                    self.visible = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                }
                win::ACTION_QUIT => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
        }

        let (settings, settings_open, dirty, editing) = {
            let st = self.settings.lock().unwrap();
            (st.settings.clone(), st.open, st.geometry_dirty, st.ui.edit_position)
        };

        #[cfg(windows)]
        {
            // плашка сквозная для мыши, кроме режима перетаскивания
            if let Some(window) = frame.winit_window() {
                use winit::raw_window_handle::HasWindowHandle;
                if let winit::raw_window_handle::RawWindowHandle::Win32(h) =
                    window.window_handle().unwrap().as_raw()
                {
                    win::set_click_through(h.hwnd.get() as isize, !editing);
                }
            }
        }
        if dirty {
            self.settings.lock().unwrap().geometry_dirty = false;
            self.geometry_dirty = true;
        }
        // «Запомнить положение окна»: снимаем текущую позицию плашки и пишем как своё место
        let remember = {
            let mut st = self.settings.lock().unwrap();
            std::mem::take(&mut st.remember_position)
        };
        if remember {
            let ppp = ctx.pixels_per_point().max(0.1);
            if let Some(r) = ctx.input(|i| i.viewport().outer_rect) {
                let mut st = self.settings.lock().unwrap();
                st.settings.geometry.position = "custom".into();
                st.settings.geometry.x = (r.min.x * ppp).round() as i32;
                st.settings.geometry.y = (r.min.y * ppp).round() as i32;
                st.geometry_dirty = true;
            }
        }
        if self.geometry_dirty {
            self.apply_geometry(&ctx);
        }
        if settings_open {
            spawn_viewport(&ctx, self.settings.clone());
        }

        // автоочистка по простою
        let idle = settings.behaviour.idle_clear_sec.max(0) as u64;
        if idle > 0 {
            let mut c = self.caption.lock().unwrap();
            if let Some(t) = c.changed_at {
                if t.elapsed().as_secs() > idle {
                    c.clear();
                }
            }
        }

        if self.visible {
            let c = self.caption.lock().unwrap();
            overlay::draw_overlay(ui, &settings, &c);
        }

        // режим перетаскивания: тянем плашку мышью, место запоминается
        if editing && self.visible {
            let resp = ui.interact(ui.max_rect(), egui::Id::new("lcru-drag"), egui::Sense::click_and_drag());
            if resp.drag_started() {
                ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            if resp.drag_stopped() {
                self.settings.lock().unwrap().remember_position = true;
            }
            ui.painter().rect_stroke(
                ui.max_rect(),
                4.0,
                egui::Stroke::new(1.5, egui::Color32::from_rgb(90, 170, 255)),
                egui::StrokeKind::Inside,
            );
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn main() -> eframe::Result<()> {
    init_logging();

    #[cfg(windows)]
    {
        if win::single_instance().is_none() {
            tracing::info!("приложение уже запущено, выходим");
            return Ok(());
        }
        let icon = {
            let mut dir = std::env::current_exe().unwrap_or_default();
            dir.pop();
            dir.join("assets").join("icon.png")
        };
        win::start_tray(icon.exists().then_some(icon));
    }

    let path = settings_path();
    let mut settings = Settings::load_or_default(&path);
    // установщик умеет сам ставить автозапуск: чекбокс должен показывать реальное состояние
    #[cfg(windows)]
    {
        settings.behaviour.autostart = win::autostart_enabled();
    }
    tracing::info!("настройки: {}", path.display());

    let options = eframe::NativeOptions {
        renderer: match std::env::var("LCRU_RENDERER").as_deref() {
            Ok("glow") => eframe::Renderer::Glow,
            _ => eframe::Renderer::Wgpu,
        },
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_inner_size([760.0, 150.0])
            .with_position([220.0, 400.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Live Captions RU",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, settings, path)))),
    )
}
