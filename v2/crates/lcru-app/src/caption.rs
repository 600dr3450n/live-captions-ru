//! Состояние субтитров, общее между движком и интерфейсом.

use lcru_engine::Word;
use std::time::Instant;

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

    pub fn update(&mut self, committed: Vec<Word>, open: Vec<Word>, tail: Vec<Word>) {
        if self.committed == committed && self.open == open && self.tail == tail {
            return;
        }
        // слова, стоящие в начале списка и совпадающие по тексту, сохраняют свой возраст:
        // так подсветка гаснет по времени, а не по перестройке списков
        let old = self.texts().iter().map(|s| s.to_string()).collect::<Vec<_>>();
        self.committed = committed;
        self.open = open;
        self.tail = tail;
        let new = self.texts().iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let common = old.iter().zip(new.iter()).take_while(|(a, b)| a == b).count();
        let now = Instant::now();
        let mut born: Vec<Instant> = self.born.iter().take(common).copied().collect();
        born.resize(new.len(), now);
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
