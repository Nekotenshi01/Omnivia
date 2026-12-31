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

/// Ordre d’écoute, choisi par le bouton « aléatoire ».
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shuffle {
    #[default]
    Off,
    Random,
    /// Des pistes les moins écoutées aux plus écoutées ; à égalité, au hasard.
    Least,
    /// Les favoris seulement, au hasard.
    Favorites,
}

/// Ce que l’ordre d’écoute doit savoir d’une piste.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Fact {
    pub plays: i64,
    pub favorite: bool,
}

#[derive(Debug, Default)]
pub struct Queue {
    items: Vec<i64>,
    /// Une entrée par piste de `items` ; vide si rien n’est connu.
    facts: Vec<Fact>,
    /// Indices de `items` dans l'ordre de lecture.
    order: Vec<usize>,
    /// Position dans `order`.
    at: usize,
    pub repeat: Repeat,
    shuffle: Shuffle,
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

    pub fn shuffle(&self) -> Shuffle {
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
        self.facts.clear();
        self.arrange(start.min(self.items.len().saturating_sub(1)));
    }

    /// Écoutes et favoris, dans l’ordre de `items` ; pris en compte au prochain
    /// [`Queue::set_shuffle`].
    pub fn set_facts(&mut self, facts: Vec<Fact>) {
        self.facts = facts;
    }

    /// Choisit la première piste selon l’ordre d’écoute, au lieu d’une piste donnée.
    pub fn begin(&mut self) {
        let mut choice: Vec<usize> = (0..self.items.len()).collect();
        match self.shuffle {
            Shuffle::Off => choice.truncate(1),
            Shuffle::Random => {}
            Shuffle::Least => {
                let least = choice.iter().map(|&i| self.fact(i).plays).min();
                choice.retain(|&i| Some(self.fact(i).plays) == least);
            }
            Shuffle::Favorites => choice.retain(|&i| self.fact(i).favorite),
        }
        if !choice.is_empty() {
            let at = usize::try_from(self.random() % choice.len() as u64).unwrap_or(0);
            self.arrange(choice[at]);
        }
    }

    fn fact(&self, index: usize) -> Fact {
        self.facts.get(index).copied().unwrap_or_default()
    }

    pub fn set_shuffle(&mut self, shuffle: Shuffle) {
        self.shuffle = shuffle;
        self.arrange(self.index().unwrap_or(0));
    }

    /// Choisit la piste d'indice `index` dans `items`.
    pub fn select(&mut self, index: usize) -> Option<i64> {
        if index >= self.items.len() {
            return None;
        }
        self.at = match self.order.iter().position(|&i| i == index) {
            Some(at) => at,
            // Hors des favoris : elle passe quand même, puis l’ordre reprend.
            None => {
                let at = (self.at + 1).min(self.order.len());
                self.order.insert(at, index);
                at
            }
        };
        self.current()
    }

    /// Suivant demandé par l'utilisateur : revient au début après la dernière.
    pub fn forward(&mut self) -> Option<i64> {
        self.step(1)
    }

    pub fn backward(&mut self) -> Option<i64> {
        self.step(self.order.len().saturating_sub(1))
    }

    /// Une piste d’avant le mode « favoris » n’est pas rejouée au tour suivant.
    fn follows(&self, at: usize) -> bool {
        self.shuffle != Shuffle::Favorites || self.fact(self.order[at]).favorite
    }

    /// Un favori ajouté ou retiré pendant l’écoute ; ce qui est déjà passé ne revient pas.
    pub fn set_favorite(&mut self, index: usize, favorite: bool) {
        if index >= self.items.len() {
            return;
        }
        self.facts.resize(self.items.len(), Fact::default());
        self.facts[index].favorite = favorite;
        if self.shuffle != Shuffle::Favorites {
            return;
        }
        let place = self.order.iter().position(|&i| i == index);
        match place {
            None if favorite => {
                let after = self.order.len() - self.at;
                let at = self.at + 1 + usize::try_from(self.random() % after as u64).unwrap_or(0);
                self.order.insert(at.min(self.order.len()), index);
            }
            Some(at) if !favorite && at > self.at => {
                self.order.remove(at);
            }
            _ => {}
        }
    }

    fn step(&mut self, by: usize) -> Option<i64> {
        let count = self.order.len();
        for _ in 0..count {
            self.at = (self.at + by) % count;
            if self.follows(self.at) {
                break;
            }
        }
        self.current()
    }

    /// Fin naturelle d'une piste ; `None` : la lecture s'arrête.
    pub fn advance(&mut self) -> Option<i64> {
        match self.repeat {
            Repeat::One => self.current(),
            Repeat::All => self.forward(),
            Repeat::Off => {
                self.at = (self.at + 1..self.order.len()).find(|&at| self.follows(at))?;
                self.current()
            }
        }
    }

    /// Retire la piste d'indice `index` ; si c'était la courante, la suivante prend sa place.
    pub fn remove(&mut self, index: usize) {
        if index >= self.items.len() {
            return;
        }
        let removed = self.order.iter().position(|&i| i == index);
        self.items.remove(index);
        if index < self.facts.len() {
            self.facts.remove(index);
        }
        if let Some(removed) = removed {
            self.order.remove(removed);
            if removed < self.at {
                self.at -= 1;
            }
        }
        for i in &mut self.order {
            if *i > index {
                *i -= 1;
            }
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
        if self.shuffle == Shuffle::Off || self.items.is_empty() {
            return;
        }
        // La piste courante en tête, puis toutes les autres une seule fois.
        self.order.swap(0, current);
        for i in (2..self.order.len()).rev() {
            let j = 1 + usize::try_from(self.random() % i as u64).unwrap_or(0);
            self.order.swap(i, j);
        }
        self.at = 0;
        let mut rest = self.order.split_off(1);
        match self.shuffle {
            // Tri stable : le hasard départage les pistes autant écoutées.
            Shuffle::Least => rest.sort_by_key(|&i| self.fact(i).plays),
            Shuffle::Favorites => rest.retain(|&i| self.fact(i).favorite),
            Shuffle::Off | Shuffle::Random => {}
        }
        self.order.append(&mut rest);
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
        q.set_shuffle(Shuffle::Random);
        assert_eq!(q.current(), Some(30));
        let mut seen = vec![30];
        while let Some(id) = q.advance() {
            seen.push(id);
        }
        seen.sort_unstable();
        assert_eq!(seen, [10, 20, 30, 40]);
        let current = q.current();
        q.set_shuffle(Shuffle::Off);
        assert_eq!(q.current(), current);
    }

    fn known(plays: [i64; 4], favorites: [bool; 4]) -> Vec<Fact> {
        plays
            .into_iter()
            .zip(favorites)
            .map(|(plays, favorite)| Fact { plays, favorite })
            .collect()
    }

    #[test]
    fn des_moins_ecoutees_aux_plus_ecoutees() {
        let mut q = queue(0);
        q.set_facts(known([9, 5, 0, 2], [false; 4]));
        q.set_shuffle(Shuffle::Least);
        assert_eq!(q.current(), Some(10));
        assert_eq!([q.advance(), q.advance()], [Some(30), Some(40)]);
        assert_eq!([q.advance(), q.advance()], [Some(20), None]);
    }

    #[test]
    fn premiere_piste_selon_l_ordre_d_ecoute() {
        let mut q = queue(0);
        q.set_facts(known([9, 5, 0, 2], [false, true, false, false]));
        for (mode, first) in [
            (Shuffle::Off, 10),
            (Shuffle::Least, 30),
            (Shuffle::Favorites, 20),
        ] {
            q.set_shuffle(mode);
            q.begin();
            assert_eq!(q.current(), Some(first), "{mode:?}");
            q.select(0);
        }
        Queue::new(1).begin();
    }

    #[test]
    fn favoris_seulement() {
        let mut q = queue(0);
        q.set_facts(known([0; 4], [false, true, false, true]));
        q.set_shuffle(Shuffle::Favorites);
        q.repeat = Repeat::All;
        let mut seen: Vec<_> = (0..4).filter_map(|_| q.advance()).collect();
        seen.sort_unstable();
        assert_eq!(seen, [20, 20, 40, 40]);
        // Choisie à la main, une autre piste passe ; la suite reste aux favoris.
        assert_eq!(q.select(2), Some(30));
        assert!(matches!(q.advance(), Some(20 | 40)));
        q.remove(0);
        assert!(matches!(q.current(), Some(20 | 40)));
        // Sans aucun favori, la piste en cours reste seule.
        let mut q = queue(1);
        q.set_facts(known([0; 4], [false; 4]));
        q.set_shuffle(Shuffle::Favorites);
        assert_eq!((q.advance(), q.current()), (None, Some(20)));
    }

    #[test]
    fn favori_change_pendant_l_ecoute() {
        let mut q = queue(0);
        q.set_facts(known([0; 4], [true, true, true, false]));
        q.set_shuffle(Shuffle::Favorites);
        let second = q.advance();
        // Le nouveau favori s’ajoute à la suite, sans rejouer ce qui est passé.
        q.set_favorite(3, true);
        assert_eq!(q.current(), second);
        let mut rest: Vec<_> = std::iter::from_fn(|| q.advance()).collect();
        assert_eq!(rest.len(), 2);
        rest.extend([Some(10), second].into_iter().flatten());
        rest.sort_unstable();
        assert_eq!(rest, [10, 20, 30, 40]);
        q.set_favorite(9, true);
    }

    #[test]
    fn favoris_sans_repetition_s_arretent_a_la_fin() {
        let mut q = queue(0);
        q.set_facts(known([0; 4], [true, true, false, false]));
        q.set_shuffle(Shuffle::Favorites);
        q.advance();
        // Une piste choisie hors des favoris, puis retour en arrière.
        q.select(2);
        q.backward();
        assert_eq!(q.advance(), None);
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
