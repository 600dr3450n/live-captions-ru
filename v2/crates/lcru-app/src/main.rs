mod overlay;

use eframe::egui;
use lcru_config::{Settings, settings_path};
use std::path::PathBuf;

struct App {
    settings: Settings,
    path: PathBuf,
    caption: String,
    settings_open: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, settings: Settings, path: PathBuf) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Self {
            settings,
            path,
            caption: "Так, проверяем: строка субтитров должна быть читаемой на любом фоне.".into(),
            settings_open: true,
        }
    }
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0] // окно прозрачное: рисуем только подложку и текст
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        overlay::draw_overlay(ui, &self.settings, &self.caption);

        if self.settings_open {
            let mut open = true;
            egui::Window::new("Live Captions RU — настройки")
                .open(&mut open)
                .default_pos([40.0, 40.0])
                .default_width(360.0)
                .show(&ctx, |ui| {
                    ui.heading("Текст");
                    ui.add(egui::Slider::new(&mut self.settings.appearance.font_size_px, 10..=120).text("Размер, px"));
                    ui.checkbox(&mut self.settings.appearance.bold, "Полужирный");
                    ui.checkbox(&mut self.settings.appearance.outline_enabled, "Обводка");
                    ui.add(egui::Slider::new(&mut self.settings.appearance.outline_width, 0.0..=8.0).text("Толщина обводки"));
                    ui.checkbox(&mut self.settings.appearance.backdrop_enabled, "Подложка");
                    ui.add(egui::Slider::new(&mut self.settings.appearance.corner_radius, 0..=60).text("Скругление"));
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

    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_inner_size([760.0, 150.0])
            .with_position([220.0, 780.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Live Captions RU",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, settings, path)))),
    )
}
