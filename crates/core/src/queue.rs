//! File de lecture : ordre, répétition et lecture aléatoire. Sans entrées-sorties.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Debug, Default)]
pub struct Queue {
    items: Vec<i64>,
    /// Indices de `items` dans l'ordre de lecture.
    order: Vec<usize>,
    /// Position dans `order`.
    at: usize,
    pub repeat: Repeat,
    shuffle: bool,
    seed: u64,
}

impl Queue {
    pub fn new(seed: u64) -> Self {
        Self {
            seed: seed | 1,
            ..Self::default()
        }
    }

    pub fn items(&self) -> &[i64] {
        &self.items
    }

    pub fn shuffle(&self) -> bool {
        self.shuffle
    }

    /// Indice de la piste courante dans `items`.
    pub fn index(&self) -> Option<usize> {
        self.order.get(self.at).copied()
    }

    pub fn current(&self) -> Option<i64> {
        self.index().map(|i| self.items[i])
    }

    /// Remplace la file et se place sur `start` (ramené dans la liste).
    pub fn load(&mut self, items: Vec<i64>, start: usize) {
        self.items = items;
        self.arrange(start.min(self.items.len().saturating_sub(1)));
    }

    pub fn set_shuffle(&mut self, shuffle: bool) {
        self.shuffle = shuffle;
        self.arrange(self.index().unwrap_or(0));
    }

    /// Choisit la piste d'indice `index` dans `items`.
    pub fn select(&mut self, index: usize) -> Option<i64> {
        self.at = self.order.iter().position(|&i| i == index)?;
        self.current()
    }

    /// Suivant demandé par l'utilisateur : revient au début après la dernière.
    pub fn forward(&mut self) -> Option<i64> {
        if self.order.is_empty() {
            return None;
        }
        self.at = (self.at + 1) % self.order.len();
        self.current()
    }

    pub fn backward(&mut self) -> Option<i64> {
        if self.order.is_empty() {
            return None;
        }
        self.at = (self.at + self.order.len() - 1) % self.order.len();
        self.current()
    }

    /// Fin naturelle d'une piste ; `None` : la lecture s'arrête.
    pub fn advance(&mut self) -> Option<i64> {
        match self.repeat {
            Repeat::One => self.current(),
            Repeat::All => self.forward(),
            Repeat::Off if self.at + 1 < self.order.len() => self.forward(),
            Repeat::Off => None,
        }
    }

    /// Retire la piste d'indice `index` ; si c'était la courante, la suivante prend sa place.
    pub fn remove(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        let removed = self.order.iter().position(|&i| i == index).unwrap_or(0);
        self.items.remove(index);
        self.order.remove(removed);
        for i in &mut self.order {
            if *i > index {
                *i -= 1;
            }
        }
        if removed < self.at {
            self.at -= 1;
        }
        self.at = self.at.min(self.order.len().saturating_sub(1));
    }

    fn random(&mut self) -> u64 {
        // xorshift : suffisant pour mélanger une liste.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        self.seed
    }

    fn arrange(&mut self, current: usize) {
        self.order = (0..self.items.len()).collect();
        self.at = current;
        if !self.shuffle || self.items.is_empty() {
            return;
        }
        // La piste courante en tête, puis toutes les autres une seule fois.
        self.order.swap(0, current);
        for i in (2..self.order.len()).rev() {
            let j = 1 + usize::try_from(self.random() % i as u64).unwrap_or(0);
            self.order.swap(i, j);
        }
        self.at = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(start: usize) -> Queue {
        let mut queue = Queue::new(42);
        queue.load(vec![10, 20, 30, 40], start);
        queue
    }

    #[test]
    fn suivant_precedent_et_repetition() {
        let mut q = queue(3);
        assert_eq!(q.advance(), None);
        assert_eq!(q.current(), Some(40));
        assert_eq!(q.forward(), Some(10));
        assert_eq!(q.backward(), Some(40));
        q.repeat = Repeat::All;
        assert_eq!(q.advance(), Some(10));
        q.repeat = Repeat::One;
        assert_eq!(q.advance(), Some(10));
        assert_eq!(q.forward(), Some(20));
    }

    #[test]
    fn aleatoire_passe_une_fois_par_chaque_piste() {
        let mut q = queue(2);
        q.set_shuffle(true);
        assert_eq!(q.current(), Some(30));
        let mut seen = vec![30];
        while let Some(id) = q.advance() {
            seen.push(id);
        }
        seen.sort_unstable();
        assert_eq!(seen, [10, 20, 30, 40]);
        let current = q.current();
        q.set_shuffle(false);
        assert_eq!(q.current(), current);
    }

    #[test]
    fn retrait_de_pistes() {
        let mut q = queue(1);
        q.remove(0);
        assert_eq!(q.current(), Some(20));
        q.remove(0);
        assert_eq!(q.current(), Some(30));
        q.remove(1);
        assert_eq!(q.current(), Some(30));
        q.remove(0);
        assert_eq!((q.current(), q.forward(), q.advance()), (None, None, None));
    }
}
