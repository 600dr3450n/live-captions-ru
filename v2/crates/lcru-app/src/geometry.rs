//! Раскладка окна субтитров: мониторы и расчёт позиции/размера по настройкам.

use lcru_config::Geometry;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct MonitorInfo {
    pub name: String,
    pub primary: bool,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    // рабочая область (без панели задач)
    pub work_x: i32,
    pub work_y: i32,
    pub work_w: i32,
    pub work_h: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// Список мониторов.
#[cfg(windows)]
pub fn monitors() -> Vec<MonitorInfo> {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW,
    };

    unsafe extern "system" fn callback(
        monitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let list = &mut *(data.0 as *mut Vec<MonitorInfo>);
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        unsafe {
            if GetMonitorInfoW(monitor, &mut info.monitorInfo as *mut _ as *mut _).as_bool() {
                let name = String::from_utf16_lossy(
                    &info.szDevice[..info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len())],
                );
                let m = &info.monitorInfo;
                list.push(MonitorInfo {
                    name,
                    primary: (m.dwFlags & 1) != 0, // MONITORINFOF_PRIMARY
                    x: m.rcMonitor.left,
                    y: m.rcMonitor.top,
                    w: m.rcMonitor.right - m.rcMonitor.left,
                    h: m.rcMonitor.bottom - m.rcMonitor.top,
                    work_x: m.rcWork.left,
                    work_y: m.rcWork.top,
                    work_w: m.rcWork.right - m.rcWork.left,
                    work_h: m.rcWork.bottom - m.rcWork.top,
                });
            }
        }
        BOOL(1)
    }

    let mut list: Vec<MonitorInfo> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(callback),
            LPARAM(&mut list as *mut Vec<MonitorInfo> as isize),
        );
    }
    list.sort_by_key(|m| (m.x, m.y));
    list
}

#[cfg(not(windows))]
pub fn monitors() -> Vec<MonitorInfo> {
    vec![MonitorInfo {
        name: "DISPLAY1".into(),
        primary: true,
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
        work_x: 0,
        work_y: 0,
        work_w: 1920,
        work_h: 1040,
    }]
}

/// Высота окна под `max_lines` строк с заданным шрифтом и отступами.
pub fn overlay_height(settings: &lcru_config::Settings) -> i32 {
    let a = &settings.appearance;
    let line = (a.font_size_px.max(10) as f32 * a.line_spacing.max(0.8) * 1.30).ceil() as i32;
    let lines = settings.geometry.max_lines.clamp(1, 20);
    let shadow = if a.shadow { a.shadow_size.clamp(1, 30) } else { 0 };
    (line * lines + 2 * a.padding_y.max(0) + 2 * (a.outline_width.ceil() as i32).max(0) + 2 * shadow).max(24)
}

/// Считает положение и размер окна по настройкам и выбранному монитору.
pub fn place(settings: &lcru_config::Settings, monitors: &[MonitorInfo]) -> Placement {
    let g: &Geometry = &settings.geometry;
    if monitors.is_empty() {
        return Placement { x: 0, y: 0, w: 760, h: overlay_height(settings) };
    }
    let idx = (g.monitor.max(0) as usize).min(monitors.len() - 1);
    let m = &monitors[idx];
    let area = if g.avoid_taskbar {
        (m.work_x, m.work_y, m.work_w, m.work_h)
    } else {
        (m.x, m.y, m.w, m.h)
    };
    let (ax, ay, aw, ah) = area;

    let w = if g.width_px > 0 { g.width_px } else { aw * g.width_percent / 100 };
    let w = w.clamp(120, aw);
    let h = overlay_height(settings).clamp(24, ah);
    let margin = g.margin.max(0);

    let (x, y) = match g.position.as_str() {
        "top" => (ax + (aw - w) / 2, ay + margin),
        "center" => (ax + (aw - w) / 2, ay + (ah - h) / 2),
        "custom" => (g.x, g.y),
        _ => (ax + (aw - w) / 2, ay + ah - h - margin), // bottom
    };
    Placement { x, y, w, h }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lcru_config::Settings;

    fn mon() -> MonitorInfo {
        MonitorInfo {
            name: "M".into(),
            primary: true,
            x: 0,
            y: 0,
            w: 1920,
            h: 1080,
            work_x: 0,
            work_y: 0,
            work_w: 1920,
            work_h: 1040,
        }
    }

    #[test]
    fn bottom_uses_work_area_and_centers() {
        let s = Settings::default();
        let p = place(&s, &[mon()]);
        assert_eq!(p.w, 768); // 40% от 1920
        assert_eq!(p.x, (1920 - p.w) / 2);
        assert_eq!(p.y, 1040 - p.h - 40);
    }

    #[test]
    fn top_and_center_positions() {
        let mut s = Settings::default();
        s.geometry.position = "top".into();
        let p = place(&s, &[mon()]);
        assert_eq!(p.y, 40);

        s.geometry.position = "center".into();
        let p = place(&s, &[mon()]);
        assert_eq!(p.y, (1040 - p.h) / 2);
    }

    #[test]
    fn custom_and_width_px() {
        let mut s = Settings::default();
        s.geometry.position = "custom".into();
        s.geometry.x = 300;
        s.geometry.y = 200;
        s.geometry.width_px = 500;
        let p = place(&s, &[mon()]);
        assert_eq!((p.x, p.y, p.w), (300, 200, 500));
    }

    #[test]
    fn ignores_taskbar_when_asked() {
        let mut s = Settings::default();
        s.geometry.avoid_taskbar = false;
        let p = place(&s, &[mon()]);
        assert_eq!(p.y, 1080 - p.h - 40);
    }
}
