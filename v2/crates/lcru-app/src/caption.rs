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
    /// Когда последний раз менялся текст.
    pub changed_at: Option<Instant>,
}

impl Default for Caption {
    fn default() -> Self {
        Self { committed: Vec::new(), open: Vec::new(), tail: Vec::new(), changed_at: None }
    }
}

impl Caption {
    /// Все слова подряд: готовые, затем текущее предложение.
    pub fn words(&self) -> Vec<&Word> {
        self.committed.iter().chain(self.open.iter()).chain(self.tail.iter()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.committed.is_empty() && self.open.is_empty() && self.tail.is_empty()
    }

    pub fn update(&mut self, committed: Vec<Word>, open: Vec<Word>, tail: Vec<Word>) {
        if self.committed != committed || self.open != open || self.tail != tail {
            self.committed = committed;
            self.open = open;
            self.tail = tail;
            self.changed_at = Some(Instant::now());
        }
    }

    pub fn clear(&mut self) {
        self.committed.clear();
        self.open.clear();
        self.tail.clear();
        self.changed_at = Some(Instant::now());
    }
}
