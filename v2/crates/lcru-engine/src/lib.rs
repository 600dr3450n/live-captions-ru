//! Распознавание через TinyASR: модель, потоковая сессия, накопление готового текста.
//!
//! Движок держит:
//! - `committed` — слова законченных предложений (они уже не меняются);
//! - `open` — текущее предложение после прохода с полным контекстом;
//! - `tail` — хвост текущего предложения из потокового прохода (самые свежие слова).
//!
//! Наружу отдаётся срез этих трёх списков, выводит их уже интерфейс.

use std::path::Path;

pub use tinyasr::SAMPLE_RATE;

pub const ASR_FILE: &str = "en-ru-uk.tzf";
pub const VAD_FILE: &str = "silero_vad.onnx";
pub const PARA_FILE: &str = "tinypar.tpar";
pub const DEFAULT_LANG: &str = "ru";

/// Слово с таймингами.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: f32,
    pub end: f32,
}

fn words_of(v: Vec<tinyasr::Word>) -> Vec<Word> {
    v.into_iter().map(|w| Word { text: w.text, start: w.start, end: w.end }).collect()
}

pub struct Recognizer {
    // Models живёт столько же, сколько и сессия; проще всего отдать его в утечку.
    _models: &'static tinyasr::Models,
    session: tinyasr::Session<'static>,
    committed: Vec<Word>,
    open: Vec<Word>,
    tail: Vec<Word>,
}

impl Recognizer {
    /// Загружает модели из каталога и открывает потоковую сессию.
    pub fn new(dir: &Path, lang: &str, threads: usize) -> Result<Self, String> {
        let asr = dir.join(ASR_FILE);
        let vad = dir.join(VAD_FILE);
        if !asr.exists() {
            return Err(format!("нет модели распознавания: {}", asr.display()));
        }
        if !vad.exists() {
            return Err(format!("нет модели VAD: {}", vad.display()));
        }
        let mut models = tinyasr::Models::load_file(&asr, &vad)
            .map_err(|e| format!("загрузка моделей: {e}"))?;
        let para = dir.join(PARA_FILE);
        if para.exists() {
            let _ = models.set_para_file(Some(&para));
        }
        if threads > 1 {
            models.set_threads(threads);
        }
        let models: &'static tinyasr::Models = Box::leak(Box::new(models));
        Self::from_models(models, lang)
    }

    /// Новая сессия поверх уже загруженных моделей (не перечитывает файлы).
    pub fn from_models(models: &'static tinyasr::Models, lang: &str) -> Result<Self, String> {
        let session = tinyasr::Session::new(models, lang, tinyasr::Options::default())
            .map_err(|e| format!("сессия: {e}"))?;
        Ok(Self {
            _models: models,
            session,
            committed: Vec::new(),
            open: Vec::new(),
            tail: Vec::new(),
        })
    }

    /// Подаёт 16 кГц моно float. Возвращает true, если текст изменился.
    pub fn push(&mut self, pcm: &[f32]) -> bool {
        let events = self.session.push(pcm);
        self.apply(events)
    }

    pub fn finish(&mut self) -> bool {
        let events = self.session.finish();
        self.apply(events)
    }

    fn apply(&mut self, events: Vec<tinyasr::Event>) -> bool {
        let mut changed = false;
        for e in events {
            match e {
                tinyasr::Event::Commit(words) if !words.is_empty() => {
                    self.committed.extend(words_of(words));
                    changed = true;
                }
                tinyasr::Event::Replace(words) => {
                    let next = words_of(words);
                    if next != self.committed {
                        self.committed = next;
                        changed = true;
                    }
                }
                tinyasr::Event::Partial { open, tail } => {
                    let (next_open, next_tail) = (words_of(open), words_of(tail));
                    if next_open != self.open || next_tail != self.tail {
                        self.open = next_open;
                        self.tail = next_tail;
                        changed = true;
                    }
                }
                _ => {}
            }
        }
        changed
    }

    /// Готовые слова законченных предложений.
    pub fn committed(&self) -> &[Word] {
        &self.committed
    }

    /// Текущее предложение целиком: передекодированные слова плюс потоковый хвост.
    pub fn current(&self) -> Vec<&Word> {
        self.open.iter().chain(self.tail.iter()).collect()
    }

    pub fn open(&self) -> &[Word] {
        &self.open
    }

    pub fn tail(&self) -> &[Word] {
        &self.tail
    }

    /// Забыть готовый текст (автоочистка по простою), не трогая незакрытое предложение.
    pub fn clear_committed(&mut self) {
        self.committed.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.committed.is_empty() && self.open.is_empty() && self.tail.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Модели, загруженные один раз на весь прогон золотого набора.
    fn load_models(dir: &std::path::Path, threads: usize) -> &'static tinyasr::Models {
        let asr = dir.join(ASR_FILE);
        let vad = dir.join(VAD_FILE);
        let mut models = tinyasr::Models::load_file(&asr, &vad).expect("загрузка моделей");
        let para = dir.join(PARA_FILE);
        if para.exists() { let _ = models.set_para_file(Some(&para)); }
        if threads > 1 { models.set_threads(threads); }
        Box::leak(Box::new(models))
    }

    fn model_dir() -> Option<std::path::PathBuf> {
        for p in [
            "/home/gaffer/work/tinyasr",
            "/home/gaffer/vms/win11/share/tinyasr_models",
            "models",
        ] {
            let d = std::path::PathBuf::from(p);
            if d.join(ASR_FILE).exists() && d.join(VAD_FILE).exists() {
                return Some(d);
            }
        }
        None
    }

    #[test]
    fn loads_models_and_detects_silence() {
        let Some(dir) = model_dir() else { return };
        let mut r = Recognizer::new(&dir, DEFAULT_LANG, 2).expect("модель должна загрузиться");
        let silence = vec![0.0f32; SAMPLE_RATE as usize * 2];
        assert!(!r.push(&silence), "на тишине не должно появляться текста");
        assert!(r.is_empty());
    }

    /// Прогон золотого набора FLEURS ru через движок: WER. Запускается, если задан LCRU_FLEURS_DIR.
    #[test]
    fn golden_set_wer() {
        let Ok(dir) = std::env::var("LCRU_FLEURS_DIR") else { return };
        let dir = std::path::PathBuf::from(dir);
        let n: usize = std::env::var("LCRU_FLEURS_N").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
        let tsv = std::fs::read_to_string(dir.join("test.tsv")).expect("test.tsv");
        let models = load_models(&model_dir().expect("модели"), 4);
        let mut total = (0usize, 0usize, 0usize); // S, D, I
        let mut ref_words = 0usize;
        let mut clips = 0usize;
        for line in tsv.lines().take(n) {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() < 4 { continue; }
            let audio = dir.join("audio").join("test").join(cols[1]);
            let pcm = match read_wav_16k(&audio) { Some(p) => p, None => continue };
            let mut rec = Recognizer::from_models(models, DEFAULT_LANG).expect("движок");
            let mut text = String::new();
            for chunk in pcm.chunks(SAMPLE_RATE as usize / 10) {
                rec.push(chunk);
            }
            rec.finish();
            if clips == 0 {
                println!("DBG committed={} open={} tail={} pcm={} rms={}", rec.committed().len(), rec.open().len(), rec.tail().len(), pcm.len(), { let s: f32 = pcm.iter().map(|x| x * x).sum(); (s / pcm.len().max(1) as f32).sqrt() });
            }
            for w in rec.committed() { text.push_str(&w.text); text.push(' '); }
            let r = words(cols[3]);
            let h = words(&text);
            ref_words += r.len();
            let (s, d, i) = edit_ops(&r, &h);
            total.0 += s; total.1 += d; total.2 += i;
            clips += 1;
        }
        let wer = 100.0 * (total.0 + total.1 + total.2) as f64 / ref_words.max(1) as f64;
        println!("GOLDEN clips={clips} ref_words={ref_words} S={} D={} I={} WER={wer:.2}%", total.0, total.1, total.2);
        assert!(clips > 0, "ни одного клипа не прочитано");
        assert!(wer < 15.0, "WER {wer:.2}% выше порога 15%");
    }

    fn words(s: &str) -> Vec<String> {
        s.to_lowercase()
            .replace('ё', "е")
            .chars()
            .map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { ' ' })
            .collect::<String>()
            .split_whitespace()
            .map(|w| w.trim_matches('-').to_string())
            .filter(|w| !w.is_empty())
            .collect()
    }

    fn edit_ops(r: &[String], h: &[String]) -> (usize, usize, usize) {
        let (n, m) = (r.len(), h.len());
        let mut dp = vec![vec![(0usize, 0usize, 0usize); m + 1]; n + 1];
        for i in 0..=n { dp[i][0] = (0, i, 0); }
        for j in 0..=m { dp[0][j] = (0, 0, j); } // (s, d, i) -> тут просто числа правок
        let mut cost = vec![vec![0usize; m + 1]; n + 1];
        for i in 1..=n { cost[i][0] = i; }
        for j in 1..=m { cost[0][j] = j; }
        for i in 1..=n {
            for j in 1..=m {
                let sub = cost[i - 1][j - 1] + usize::from(r[i - 1] != h[j - 1]);
                let del = cost[i - 1][j] + 1;
                let ins = cost[i][j - 1] + 1;
                cost[i][j] = sub.min(del).min(ins);
            }
        }
        // обратный проход, чтобы разделить замены/пропуски/вставки
        let (mut i, mut j) = (n, m);
        let (mut s, mut d, mut ins) = (0usize, 0usize, 0usize);
        while i > 0 || j > 0 {
            if i > 0 && j > 0 && cost[i][j] == cost[i - 1][j - 1] + usize::from(r[i - 1] != h[j - 1]) && r[i - 1] == h[j - 1] {
                i -= 1; j -= 1;
            } else if i > 0 && j > 0 && cost[i][j] == cost[i - 1][j - 1] + 1 {
                s += 1; i -= 1; j -= 1;
            } else if i > 0 && cost[i][j] == cost[i - 1][j] + 1 {
                d += 1; i -= 1;
            } else {
                ins += 1; j -= 1;
            }
        }
        let _ = &mut dp;
        (s, d, ins)
    }

    fn read_wav_16k(path: &std::path::Path) -> Option<Vec<f32>> {
        let data = std::fs::read(path).ok()?;
        if data.len() < 44 || &data[0..4] != b"RIFF" { return None; }
        // FLEURS пишет 32-битный float, но читаем и 16-бит PCM тоже
        let mut pos = 12usize;
        let mut is_float = false;
        let mut bits = 16usize;
        while pos + 8 <= data.len() {
            let id = &data[pos..pos + 4];
            let size = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]) as usize;
            let body = &data[pos + 8..(pos + 8 + size).min(data.len())];
            if id == b"fmt " && body.len() >= 16 {
                let tag = u16::from_le_bytes([body[0], body[1]]);
                bits = u16::from_le_bytes([body[14], body[15]]) as usize;
                is_float = tag == 3 || (tag == 0xFFFE && bits == 32);
            }
            if id == b"data" {
                return Some(if is_float && bits == 32 {
                    body.chunks_exact(4)
                        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                        .collect()
                } else {
                    body.chunks_exact(2)
                        .map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0)
                        .collect()
                });
            }
            pos += 8 + size + (size & 1);
        }
        None
    }

    /// Гейт-набор: тишина, шум, тон и гул не должны давать ни одного слова.
    #[test]
    fn gate_set_no_false_positives() {
        let Ok(dir) = std::env::var("LCRU_GATE_SET") else { return };
        let dir = std::path::PathBuf::from(dir);
        let models = load_models(&model_dir().expect("модели"), 4);
        let files = ["silence_30s.wav", "noise_8k.wav", "hum_50hz.wav", "hiss_residual.wav", "noise_floor_50db.wav", "tone_8k.wav"];
        let mut checked = 0usize;
        for name in files {
            let path = dir.join(name);
            let Some(pcm) = read_wav_16k(&path) else { continue };
            let mut rec = Recognizer::from_models(models, DEFAULT_LANG).expect("движок");
            for chunk in pcm.chunks(SAMPLE_RATE as usize / 10) {
                rec.push(chunk);
            }
            rec.finish();
            let words: Vec<String> = rec.committed().iter().map(|w| w.text.clone()).collect();
            println!("GATE {name}: words={} {}", words.len(), words.join(" "));
            assert!(words.is_empty(), "ложное срабатывание на {name}: {}", words.join(" "));
            checked += 1;
        }
        assert!(checked > 0, "гейт-набор не найден: {}", dir.display());
    }
}
