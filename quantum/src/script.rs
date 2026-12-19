use crate::characters::{Ability, Character, CharacterType, KILL_ORDER, NIGHT_ORDER};
use crate::player::StartingRole;

/// A Blood on the Clocktower script grouping characters by `CharacterType`.
/// Night order and kill-interception order are derived automatically from
/// `NIGHT_ORDER` and `KILL_ORDER`.
#[derive(Clone, Debug)]
pub struct Script {
    pub townsfolk: Vec<Character>,
    pub outsiders: Vec<Character>,
    pub minions: Vec<Character>,
    pub demons: Vec<Character>,
    night_order: Vec<Ability>,
    kill_order: Vec<Ability>,
    all: Vec<Character>,
}

impl Script {
    /// Constructs a script from a slice of characters, bucketing them automatically by
    /// `CharacterType` and deriving `night_order` and `kill_order`.
    pub fn new(characters: &[Character]) -> Self {
        let mut townsfolk = Vec::new();
        let mut outsiders = Vec::new();
        let mut minions = Vec::new();
        let mut demons = Vec::new();
        let mut all = Vec::with_capacity(characters.len());

        for &c in characters {
            assert!(!all.contains(&c), "Duplicate character on script: {c}");
            all.push(c);
            match c.character_type() {
                CharacterType::Townsfolk => townsfolk.push(c),
                CharacterType::Outsider => outsiders.push(c),
                CharacterType::Minion => minions.push(c),
                CharacterType::Demon => demons.push(c),
            }
        }

        let night_order: Vec<Ability> = NIGHT_ORDER
            .iter()
            .copied()
            .filter(|ab| all.contains(&ab.character()))
            .collect();

        let kill_order: Vec<Ability> = KILL_ORDER
            .iter()
            .copied()
            .filter(|ab| all.contains(&ab.character()))
            .collect();

        Self {
            townsfolk,
            outsiders,
            minions,
            demons,
            night_order,
            kill_order,
            all,
        }
    }

    /// Returns `true` if `ch` is on this script.
    pub fn has_character(&self, ch: Character) -> bool {
        self.all.contains(&ch)
    }

    /// Returns all characters on this script across every character type.
    pub fn all_characters(&self) -> &[Character] {
        &self.all
    }

    /// Returns the characters on this script that a player with `role` can start as.
    pub fn characters_for(&self, role: &StartingRole) -> Vec<Character> {
        match role {
            StartingRole::Good => {
                let mut good = Vec::with_capacity(self.townsfolk.len() + self.outsiders.len());
                good.extend_from_slice(&self.townsfolk);
                good.extend_from_slice(&self.outsiders);
                good
            }
            StartingRole::Minion => self.minions.clone(),
            StartingRole::Demon { .. } => self.demons.clone(),
        }
    }

    /// Returns the ordered abilities executed each night for this script.
    pub fn night_order(&self) -> &[Ability] {
        &self.night_order
    }

    /// Returns the ordered abilities on this script that can intercept an attempted kill.
    pub fn kill_order(&self) -> &[Ability] {
        &self.kill_order
    }
}
