//! Всё, что есть только в Windows: один экземпляр, трей, клик-сквозь, автозапуск.

#![cfg(windows)]

use std::sync::atomic::{AtomicU8, Ordering};

/// Что попросил пользователь через меню трея.
pub static TRAY_ACTION: AtomicU8 = AtomicU8::new(0);
pub const ACTION_NONE: u8 = 0;
pub const ACTION_TOGGLE_VISIBLE: u8 = 1;
pub const ACTION_SETTINGS: u8 = 2;
pub const ACTION_QUIT: u8 = 3;

/// Именованный мьютекс: не даём запустить второй экземпляр.
pub struct SingleInstance {
    _handle: windows::Win32::Foundation::HANDLE,
}

pub fn single_instance() -> Option<SingleInstance> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
    use windows::Win32::System::Threading::CreateMutexW;
    #[allow(unused_imports)]
    use windows::Win32::Foundation::HANDLE;

    let name: Vec<u16> = "Local\\LiveCaptionsRU-single\0".encode_utf16().collect();
    unsafe {
        let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr()));
        if handle.is_err() {
            return None;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(SingleInstance { _handle: handle.unwrap() })
    }
}

/// Переключить окно в режим «клики проходят сквозь».
pub fn set_click_through(hwnd: isize, enabled: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT,
    };
    unsafe {
        let hwnd = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
        let mut style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if enabled {
            style |= (WS_EX_LAYERED.0 | WS_EX_TRANSPARENT.0) as isize;
        } else {
            style &= !(WS_EX_TRANSPARENT.0 as isize);
        }
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style);
    }
}

/// Автозапуск: значение в HKCU\Software\Microsoft\Windows\CurrentVersion\Run.
pub fn set_autostart(enabled: bool, exe: &std::path::Path) {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_SET_VALUE, REG_SZ,
    };
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0".encode_utf16().collect();
    let value: Vec<u16> = "Live Captions RU\0".encode_utf16().collect();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, windows::core::PCWSTR(subkey.as_ptr()), Some(0), KEY_SET_VALUE, &mut key)
            .is_err()
        {
            return;
        }
        if enabled {
            let data = HSTRING::from(format!("\"{}\"", exe.display()));
            let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, (data.len() + 1) * 2);
            let _ = RegSetValueExW(key, windows::core::PCWSTR(value.as_ptr()), Some(0), REG_SZ, Some(bytes));
        } else {
            let _ = RegDeleteValueW(key, windows::core::PCWSTR(value.as_ptr()));
        }
        let _ = RegCloseKey(key);
    }
}

/// Поднимает значок в трее в отдельном потоке со своим циклом сообщений.
pub fn start_tray(icon_png: Option<std::path::PathBuf>) {
    use muda::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIconBuilder};

    let icon = icon_png.and_then(|p| load_icon(&p));

    std::thread::Builder::new()
        .name("lcru-tray".into())
        .spawn(move || {
            let menu = Menu::new();
            let toggle = MenuItem::new("Скрыть/показать субтитры", true, None);
            let settings = MenuItem::new("Настройки", true, None);
            let quit = MenuItem::new("Выход", true, None);
            let _ = menu.append(&toggle);
            let _ = menu.append(&settings);
            let _ = menu.append(&PredefinedMenuItem::separator());
            let _ = menu.append(&quit);

            let mut builder = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("Live Captions RU");
            if let Some(icon) = icon {
                builder = builder.with_icon(icon);
            }
            let _tray = match builder.build() {
                Ok(t) => {
                    tracing::info!("значок в трее создан");
                    t
                }
                Err(e) => {
                    tracing::error!("значок в трее не создан: {e}");
                    return;
                }
            };
            let toggle_id = toggle.id().clone();
            let settings_id = settings.id().clone();
            let quit_id = quit.id().clone();

            std::thread::spawn(move || {
                let rx = MenuEvent::receiver();
                while let Ok(event) = rx.recv() {
                    let action = if event.id == toggle_id {
                        ACTION_TOGGLE_VISIBLE
                    } else if event.id == settings_id {
                        ACTION_SETTINGS
                    } else if event.id == quit_id {
                        ACTION_QUIT
                    } else {
                        ACTION_NONE
                    };
                    tracing::info!("меню трея: действие {action}");
                    TRAY_ACTION.store(action, Ordering::Relaxed);
                }
            });

            // цикл сообщений обязателен, иначе значок не отвечает
            unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, MSG};
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    DispatchMessageW(&msg);
                }
            }
        })
        .ok();
    let _ = Ordering::Relaxed;
}

fn load_icon(path: &std::path::Path) -> Option<tray_icon::Icon> {
    let bytes = std::fs::read(path).ok()?;
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let size = (info.line_size * info.height as usize).min(buf.len());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..size].to_vec(),
        _ => {
            let mut out = Vec::with_capacity(size / 3 * 4);
            for chunk in buf[..size].chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
    };
    tray_icon::Icon::from_rgba(rgba, info.width, info.height).ok()
}

/// Есть ли значение автозапуска в реестре (установщик мог поставить его сам).
pub fn autostart_enabled() -> bool {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    };
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0".encode_utf16().collect();
    let value: Vec<u16> = "Live Captions RU\0".encode_utf16().collect();
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()), Some(0), KEY_QUERY_VALUE, &mut key)
            .is_err()
        {
            return false;
        }
        let mut size: u32 = 0;
        let found = RegQueryValueExW(key, PCWSTR(value.as_ptr()), None, None, None, Some(&mut size)).is_ok();
        let _ = RegCloseKey(key);
        found && size > 0
    }
}
