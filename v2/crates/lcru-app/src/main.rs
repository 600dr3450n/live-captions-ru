mod caption;
mod overlay;
#[cfg(windows)]
mod win;

use caption::Caption;
use eframe::egui;
use lcru_config::{Settings, settings_path};
use lcru_engine::Recognizer;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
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

struct App {
    visible: bool,
    settings: Settings,
    path: PathBuf,
    shared: Arc<Mutex<Caption>>,
    settings_open: bool,
    #[allow(dead_code)]
    audio_tx: Option<Sender<Vec<f32>>>,
    status: String,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, settings: Settings, path: PathBuf) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        let shared = Arc::new(Mutex::new(Caption::default()));
        let ctx = cc.egui_ctx.clone();
        let shared_engine = shared.clone();
        let models = models_dir();
        let threads = settings.audio.threads.max(1) as usize;

        let (tx, rx) = mpsc::channel::<Vec<f32>>();
        std::thread::Builder::new()
            .name("lcru-engine".into())
            .spawn(move || {
                let mut recognizer = match Recognizer::new(&models, lcru_engine::DEFAULT_LANG, threads) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("движок не запущен: {e}");
                        return;
                    }
                };
                for chunk in rx {
                    if recognizer.push(&chunk) {
                        let mut c = shared_engine.lock().unwrap();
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

        let mut status = String::from("захват не запущен");
        let audio_tx = match lcru_audio::start_capture(settings.audio.device.clone(), tx.clone()) {
            Ok(_handle) => {
                status = String::from("слушаю");
                Some(tx)
            }
            Err(e) => {
                status = e;
                None
            }
        };

        Self { visible: true, settings, path, shared, settings_open: true, audio_tx, status }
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
                win::ACTION_SETTINGS => self.settings_open = true,
                win::ACTION_QUIT => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
            if let Some(window) = frame.winit_window() {
                use winit::raw_window_handle::HasWindowHandle;
                if let winit::raw_window_handle::RawWindowHandle::Win32(h) = window.window_handle().unwrap().as_raw() {
                    // клики проходят сквозь плашку, пока открыто окно настроек — там нужен ввод
                    win::set_click_through(h.hwnd.get() as isize, !self.settings_open);
                }
            }
            let _ = &frame;
        }


        // автоочистка по простою
        let idle = self.settings.behaviour.idle_clear_sec.max(0) as u64;
        if idle > 0 {
            let mut c = self.shared.lock().unwrap();
            if let Some(t) = c.changed_at {
                if t.elapsed().as_secs() > idle {
                    c.clear();
                }
            }
        }

        {
            let c = self.shared.lock().unwrap();
            overlay::draw_overlay(ui, &self.settings, &c);
        }

        if self.settings_open {
            let mut open = true;
            egui::Window::new("Live Captions RU — настройки")
                .open(&mut open)
                .default_pos([40.0, 40.0])
                .default_width(380.0)
                .show(&ctx, |ui| {
                    ui.label(format!("состояние: {}", self.status));
                    ui.separator();
                    ui.heading("Текст");
                    ui.add(egui::Slider::new(&mut self.settings.appearance.font_size_px, 10..=120).text("Размер, px"));
                    ui.checkbox(&mut self.settings.appearance.bold, "Полужирный");
                    ui.checkbox(&mut self.settings.appearance.outline_enabled, "Обводка");
                    ui.add(egui::Slider::new(&mut self.settings.appearance.outline_width, 0.0..=8.0).text("Толщина обводки"));
                    ui.checkbox(&mut self.settings.appearance.backdrop_enabled, "Подложка");
                    ui.add(egui::Slider::new(&mut self.settings.appearance.corner_radius, 0..=60).text("Скругление"));
                    ui.checkbox(&mut self.settings.appearance.uppercase, "Заглавными");
                    ui.separator();
                    ui.heading("Положение");
                    ui.add(egui::Slider::new(&mut self.settings.geometry.width_percent, 10..=100).text("Ширина, % экрана"));
                    ui.add(egui::Slider::new(&mut self.settings.geometry.max_lines, 1..=10).text("Строк"));
                    ui.separator();
                    if ui.button("Сохранить").clicked() {
                        match self.settings.save(&self.path) {
                            Ok(()) => tracing::info!("настройки сохранены: {}", self.path.display()),
                            Err(e) => tracing::error!("не удалось сохранить настройки: {e}"),
                        }
                    }
                });
            self.settings_open = open;
        }

        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt().with_env_filter("info").init();

    let path = settings_path();
    let settings = Settings::load_or_default(&path);
    tracing::info!("настройки: {}", path.display());

    #[cfg(windows)]
    {
        if win::single_instance().is_none() {
            tracing::info!("приложение уже запущено");
            return Ok(());
        }
        let icon = {
            let mut dir = std::env::current_exe().unwrap_or_default();
            dir.pop();
            dir.join("assets").join("icon.png")
        };
        win::start_tray(icon.exists().then_some(icon));
    }

    let options = eframe::NativeOptions {
        renderer: match std::env::var("LCRU_RENDERER").as_deref() {
            Ok("glow") => eframe::Renderer::Glow,
            _ => eframe::Renderer::Wgpu,
        },
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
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
