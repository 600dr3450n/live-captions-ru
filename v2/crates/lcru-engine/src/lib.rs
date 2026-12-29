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
}
