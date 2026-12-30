//! Состояние субтитров, общее между движком и интерфейсом.

use lcru_engine::Word;
use std::time::Instant;

/// Сколько слов истории держим: на экране всё равно не больше нескольких строк,
/// а держать весь текст за долгий сеанс незачем.
pub const MAX_WORDS: usize = 400;

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    /// Готовые слова законченных предложений.
    pub committed: Vec<Word>,
    /// Текущее предложение: полный контекст.
    pub open: Vec<Word>,
    /// Текущее предложение: потоковый хвост.
    pub tail: Vec<Word>,
    /// Когда впервые появилось каждое слово (в том же порядке, что committed+open+tail).
    pub born: Vec<Instant>,
    /// Когда последний раз менялся текст.
    pub changed_at: Option<Instant>,
}

impl Default for Caption {
    fn default() -> Self {
        Self {
            committed: Vec::new(),
            open: Vec::new(),
            tail: Vec::new(),
            born: Vec::new(),
            changed_at: None,
        }
    }
}

impl Caption {
    fn texts(&self) -> Vec<&str> {
        self.committed
            .iter()
            .chain(self.open.iter())
            .chain(self.tail.iter())
            .map(|w| w.text.as_str())
            .collect()
    }

    pub fn is_empty(&self) -> bool {
        self.committed.is_empty() && self.open.is_empty() && self.tail.is_empty()
    }

    pub fn update(&mut self, mut committed: Vec<Word>, open: Vec<Word>, tail: Vec<Word>) {
        if committed.len() > MAX_WORDS {
            // держим только хвост истории: старые слова всё равно не помещаются в строки
            let extra = committed.len() - MAX_WORDS;
            committed.drain(..extra);
        }
        if self.committed == committed && self.open == open && self.tail == tail {
            return;
        }
        // слова, стоящие в начале списка и совпадающие по тексту, сохраняют свой возраст:
        // возраст сохраняется у совпадающего хвоста: слова дописываются в конец,
        // а при обрезке истории уходят из начала
        let old: Vec<String> = self.texts().iter().map(|s| s.to_string()).collect();
        let old_born = std::mem::take(&mut self.born);
        self.committed = committed;
        self.open = open;
        self.tail = tail;
        let new: Vec<String> = self.texts().iter().map(|s| s.to_string()).collect();
        let mut suffix = 0usize;
        while suffix < old.len()
            && suffix < new.len()
            && old[old.len() - 1 - suffix] == new[new.len() - 1 - suffix]
        {
            suffix += 1;
        }
        let now = Instant::now();
        let mut born = vec![now; new.len()];
        if suffix > 0 && old_born.len() >= suffix {
            let from = old_born.len() - suffix;
            born[new.len() - suffix..].copy_from_slice(&old_born[from..]);
        }
        self.born = born;
        self.changed_at = Some(now);
    }

    pub fn clear(&mut self) {
        self.committed.clear();
        self.open.clear();
        self.tail.clear();
        self.born.clear();
        self.changed_at = Some(Instant::now());
    }

    /// Возраст слова в секундах (None, если индекса нет).
    pub fn age(&self, index: usize) -> Option<f32> {
        self.born.get(index).map(|t| t.elapsed().as_secs_f32())
    }
}
