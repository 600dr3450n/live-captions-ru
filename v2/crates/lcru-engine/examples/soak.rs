//! Проверка утечки в движке: бесконечно кормим сессию одним и тем же аудио и смотрим RSS.
use std::path::PathBuf;

fn rss_mb() -> f32 {
    std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|s| s.split_whitespace().nth(1).and_then(|v| v.parse::<f64>().ok()))
        .map(|pages| (pages * 4096.0 / 1048576.0) as f32)
        .unwrap_or(0.0)
}

fn read_wav(path: &std::path::Path) -> Vec<f32> {
    let data = std::fs::read(path).expect("wav");
    let mut pos = 12usize;
    let mut is_float = false;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
        let body = &data[pos + 8..(pos + 8 + size).min(data.len())];
        if id == b"fmt " && body.len() >= 16 {
            let tag = u16::from_le_bytes([body[0], body[1]]);
            is_float = tag == 3;
        }
        if id == b"data" {
            return if is_float {
                body.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
            } else {
                body.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect()
            };
        }
        pos += 8 + size + (size & 1);
    }
    Vec::new()
}

fn main() {
    let dir = PathBuf::from(std::env::var("LCRU_MODELS").unwrap_or_else(|_| "/home/gaffer/work/tinyasr".into()));
    let wav = PathBuf::from(std::env::var("LCRU_WAV").unwrap_or_else(|_| "/home/gaffer/work/tinyasr/fleurs_ru/data/ru_ru/audio/test/10000611681338527501.wav".into()));
    let minutes: f32 = std::env::var("LCRU_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(4.0);
    let pcm = read_wav(&wav);
    println!("wav {} сэмплов, RSS старт {:.0} МБ", pcm.len(), rss_mb());

    let mut rec = lcru_engine::Recognizer::new(&dir, lcru_engine::DEFAULT_LANG, 4).expect("движок");
    println!("модели загружены, RSS {:.0} МБ", rss_mb());

    let start = std::time::Instant::now();
    let mut last = std::time::Instant::now();
    let mut words = 0usize;
    while start.elapsed().as_secs_f32() < minutes * 60.0 {
        for chunk in pcm.chunks(1600) {
            rec.push(chunk);
        }
        if std::env::var("LCRU_FINISH").is_ok() { rec.finish(); }
        words += rec.committed().len();
        if last.elapsed().as_secs() >= 20 {
            last = std::time::Instant::now();
            println!("t={:>5.0}с RSS={:.0} МБ слов={words}", start.elapsed().as_secs(), rss_mb());
        }
    }
    println!("готово: RSS {:.0} МБ, слов {words}", rss_mb());
}
