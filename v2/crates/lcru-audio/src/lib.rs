//! Захват системного звука (Windows WASAPI loopback) и подготовка для движка:
//! 48 кГц стерео float -> моно -> 16 кГц.

pub mod resample;

use std::sync::mpsc::SyncSender;

pub use resample::Resampler;

/// Целевая частота движка.
pub const TARGET_RATE: u32 = 16_000;

/// Запущенный захват. Остановка — `stop()` или закрытие канала.
pub struct CaptureHandle {
    #[cfg(windows)]
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    #[cfg(windows)]
    thread: Option<std::thread::JoinHandle<()>>,
}

impl CaptureHandle {
    pub fn stop(mut self) {
        #[cfg(windows)]
        {
            self.stop.store(true, std::sync::atomic::Ordering::Relaxed);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }
}

/// Список устройств вывода (loopback берёт звук с них).
#[cfg(windows)]
pub fn list_devices() -> Vec<String> {
    use wasapi::{DeviceCollection, Direction, DeviceEnumerator};
    let mut out = Vec::new();
    let f = || -> Result<Vec<String>, Box<dyn std::error::Error>> {
        windows_core::init_mta()?;
        let enumerator = DeviceEnumerator::new()?;
        let collection: DeviceCollection = enumerator.get_device_collection(Direction::Render)?;
        let mut names = Vec::new();
        for dev in collection.into_iter().flatten() {
            if let Ok(name) = dev.get_friendlyname() {
                names.push(name);
            }
        }
        Ok(names)
    };
    if let Ok(v) = f() {
        out = v;
    }
    out
}

#[cfg(not(windows))]
pub fn list_devices() -> Vec<String> {
    Vec::new()
}

/// Запускает захват. `device` — подстрока имени устройства вывода; пустая строка = устройство по умолчанию.
/// Отдаёт в канал куски по 16 кГц моно float.
#[cfg(windows)]
pub fn start_capture(device: String, tx: SyncSender<Vec<f32>>) -> Result<CaptureHandle, String> {
    use std::sync::atomic::AtomicBool;
    use std::sync::mpsc::channel;
    use std::sync::Arc;
    use std::thread;
    use std::time::Duration;

    let stop = Arc::new(AtomicBool::new(false));
    let stop_copy = stop.clone();
    // WASAPI-объекты не Send, поэтому устройство ищется уже внутри потока захвата,
    // а о готовности (или ошибке) поток сообщает сюда.
    let (ready_tx, ready_rx) = channel::<Result<(), String>>();

    let handle = thread::Builder::new()
        .name("lcru-capture".into())
        .spawn(move || {
            // COM должен быть поднят в этом потоке до любых обращений к WASAPI,
            // включая перечисление устройств.
            if let Err(e) = windows_core::init_mta() {
                let _ = ready_tx.send(Err(format!("COM: {e}")));
                return;
            }
            let device = match resolve_device(&device) {
                Ok(d) => d,
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            if let Err(e) = capture_loop(device, stop_copy, tx, ready_tx) {
                eprintln!("захват остановлен: {e}");
            }
        })
        .map_err(|e| e.to_string())?;

    match ready_rx.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(CaptureHandle { stop, thread: Some(handle) }),
        Ok(Err(e)) => Err(e),
        Err(_) => Ok(CaptureHandle { stop, thread: Some(handle) }),
    }
}

#[cfg(windows)]
fn resolve_device(name: &str) -> Result<wasapi::Device, String> {
    use wasapi::{DeviceEnumerator, Direction};
    let enumerator = DeviceEnumerator::new().map_err(|e| format!("перечисление устройств: {e}"))?;
    if !name.trim().is_empty() {
        if let Ok(collection) = enumerator.get_device_collection(Direction::Render) {
            for dev in collection.into_iter().flatten() {
                if let Ok(friendly) = dev.get_friendlyname() {
                    if friendly.contains(name.trim()) {
                        return Ok(dev);
                    }
                }
            }
        }
    }
    enumerator
        .get_default_device(Direction::Render)
        .map_err(|e| format!("устройство вывода по умолчанию: {e}"))
}

#[cfg(windows)]
fn capture_loop(
    device: wasapi::Device,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    tx: SyncSender<Vec<f32>>,
    ready: std::sync::mpsc::Sender<Result<(), String>>,
) -> Result<(), Box<dyn std::error::Error>> {
    use wasapi::*;

    let mut audio_client = device.get_iaudioclient()?;
    let (_def_time, min_time) = audio_client.get_device_period()?;
    // Просим 48 кГц стерео float: WASAPI сам приведёт к этому формату (autoconvert).
    let format = WaveFormat::new(32, 32, SampleType::Float, 48_000, 2, None);
    let mode = StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: min_time };
    // устройство вывода + Direction::Capture = loopback-захват (так требует wasapi)
    audio_client.initialize_client(&format, Direction::Capture, mode, None)?;
    let h_event = audio_client.set_get_eventhandle()?;
    let capture = audio_client.get_audiocaptureclient()?;
    audio_client.start_stream()?;
    let _ = ready.send(Ok(()));

    let mut queue: std::collections::VecDeque<u8> = std::collections::VecDeque::with_capacity(48_000 * 8);
    let mut stereo: Vec<f32> = Vec::new();
    let mut mono: Vec<f32> = Vec::new();
    let mut resampler = Resampler::new(48_000, TARGET_RATE);
    let mut out: Vec<f32> = Vec::new();
    let mut pending: Vec<f32> = Vec::new();
    let mut dropped: u64 = 0;

    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
        if h_event.wait_for_event(500).is_err() {
            continue;
        }
        capture.read_from_device_to_deque(&mut queue)?;
        // байты -> f32
        stereo.clear();
        stereo.extend(
            queue
                .make_contiguous()
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        );
        queue.clear();
        if stereo.is_empty() {
            continue;
        }
        mono.clear();
        mono.extend(resample::downmix(&stereo, 2));
        out.clear();
        resampler.process(&mono, &mut out);
        pending.extend_from_slice(&out);
        // отдаём блоками по 100 мс (1600 отсчётов)
        while pending.len() >= 1600 {
            let block: Vec<f32> = pending.drain(..1600).collect();
            // канал ограничен: если движок не успевает, кусок отбрасывается,
            // но захват не блокируется и память не растёт
            match tx.try_send(block) {
                Ok(()) => {}
                Err(std::sync::mpsc::TrySendError::Full(_)) => {
                    dropped += 1;
                    if dropped % 50 == 1 {
                        eprintln!("движок не успевает: пропущено блоков {dropped}");
                    }
                }
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                    audio_client.stop_stream()?;
                    return Ok(());
                }
            }
        }
    }
    audio_client.stop_stream()?;
    Ok(())
}

/// Заглушка для не-Windows: приложение всё равно должно собираться.
#[cfg(not(windows))]
pub fn start_capture(_device: String, _tx: SyncSender<Vec<f32>>) -> Result<CaptureHandle, String> {
    Err("захват системного звука реализован только под Windows".into())
}
