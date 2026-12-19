use crate::alignment::Alignment;
use crate::characters::{Ability, Character, CharacterType};
use crate::reminder::{Reminder, TokenMap, TokenValue};
use crate::sat::{Bool, Solver, Sym};
use crate::script::Script;
use std::num::NonZeroU8;

/// Type-safe 1-based seat identifier for a player in the Town Square (`1..=N`).
/// Backed by `NonZeroU8` so `Option<PlayerId>` is niche-optimized to 1 byte.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlayerId(NonZeroU8);

impl PlayerId {
    /// Creates a `PlayerId` from a 1-based seat number (`1..=255`).
    pub fn from_seat(seat: usize) -> Self {
        let one_based = u8::try_from(seat).expect("seat number fits in u8");
        Self(NonZeroU8::new(one_based).expect("seat number must be >= 1"))
    }

    /// Creates a `PlayerId` from a 0-based `Vec` index into `Game::players`.
    pub fn from_index(index: usize) -> Self {
        Self::from_seat(index + 1)
    }

    /// Returns the 1-based seat number (`1..=N`).
    pub fn seat(self) -> usize {
        self.0.get() as usize
    }

    /// Returns the 0-based `Vec` index into `Game::players`.
    pub fn index(self) -> usize {
        (self.0.get() - 1) as usize
    }
}

/// Known starting team / role group for a player at game setup.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum StartingRole {
    Good,
    Minion,
    Demon { bluffs: Vec<Character> },
}

/// One granted or perceived layer above a player's base `character` in the ability stack.
///
/// Layer 0 is always `Player::character` (always real, with tokens in `Player::base_ability_tokens`);
/// `Player::abilities[i]` holds layer `i + 1`, granted by the ability immediately below it
/// (e.g. `[Cannibal, Pixie, Empath]` or `[Drunk, Empath*]`).
#[derive(Clone, Debug)]
pub struct AbilityLayer {
    /// Ability held at this layer (empty in worlds where the stack isn't this tall).
    pub ability: Sym<Ability>,
    /// True for real abilities (e.g. Pixie, Cannibal); false for wake-only illusions
    /// (e.g. Drunk's fake Townsfolk or a droisoned Cannibal's pretended Townsfolk).
    pub real: Bool,
    /// Reminder tokens owned by this ability instance (created fresh on grant,
    /// dropped automatically if this layer is popped or replaced).
    pub tokens: TokenMap<(Ability, Reminder)>,
}

impl AbilityLayer {
    /// Returns `true` if no ability is active at this layer in any world.
    pub fn is_empty(&self) -> bool {
        self.ability.is_empty()
    }

    /// Restricts this layer (including its reminder tokens) to worlds where `cond` holds.
    pub fn only_when(&self, cond: &Bool) -> Self {
        Self {
            ability: self.ability.only_when(cond),
            real: &self.real & cond,
            tokens: self.tokens.only_when(cond),
        }
    }

    /// Merges two layers under `cond`: takes `then_val` where `cond` holds, else `else_val`.
    pub fn if_then_else(cond: &Bool, then_val: &Self, else_val: &Self) -> Self {
        Self {
            ability: Sym::ite(cond, &then_val.ability, &else_val.ability),
            real: Bool::ite(cond, &then_val.real, &else_val.real),
            tokens: TokenMap::if_then_else(cond, &then_val.tokens, &else_val.tokens),
        }
    }
}

/// A single player seated in the Grimoire.
#[derive(Clone, Debug)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub character: Sym<Character>,
    /// Reminder tokens owned by layer 0 (`character.ability()`).
    pub base_ability_tokens: TokenMap<(Ability, Reminder)>,
    /// Granted or perceived ability layers stacked above `character` (layers `1..`).
    pub abilities: Vec<AbilityLayer>,
    pub alignment: Alignment,
    pub alive: Bool,
    /// True in worlds where this player's ability worked abnormally since dawn (for Mathematician).
    pub abnormal_today: Bool,
}

impl Player {
    /// Creates a new player with a fresh symbolic starting character drawn from the script
    /// for `role` (excluding Demon `bluffs` for Good players).
    pub fn new(
        solver: &mut Solver,
        id: PlayerId,
        name: String,
        role: &StartingRole,
        script: &Script,
        bluffs: &[Character],
    ) -> Self {
        let mut possible = script.characters_for(role);
        let alignment = match role {
            StartingRole::Good => {
                possible.retain(|c| !bluffs.contains(c));
                Alignment::Good
            }
            StartingRole::Minion | StartingRole::Demon { .. } => Alignment::Evil,
        };
        let character = Sym::fresh(solver, &possible);
        Self {
            id,
            name,
            character,
            base_ability_tokens: TokenMap::new(),
            abilities: Vec::new(),
            alignment,
            alive: Bool::TRUE,
            abnormal_today: Bool::FALSE,
        }
    }

    /// True if this player is currently alive.
    pub fn is_alive(&self) -> Bool {
        self.alive.clone()
    }

    /// True if this player is Evil.
    pub fn is_evil(&self) -> Bool {
        Bool::from(self.alignment == Alignment::Evil)
    }

    /// True if this player is Good.
    pub fn is_good(&self) -> Bool {
        Bool::from(self.alignment == Alignment::Good)
    }

    /// True if this player's current character has type `ty`.
    pub fn is_type(&self, ty: CharacterType) -> Bool {
        self.character.matches(|c| c.character_type() == ty)
    }

    /// True if this player's current character is a Townsfolk.
    pub fn is_townsfolk(&self) -> Bool {
        self.is_type(CharacterType::Townsfolk)
    }

    /// True if this player's current character is an Outsider.
    pub fn is_outsider(&self) -> Bool {
        self.is_type(CharacterType::Outsider)
    }

    /// True if this player's current character is a Minion.
    pub fn is_minion(&self) -> Bool {
        self.is_type(CharacterType::Minion)
    }

    /// True if this player's current character is a Demon.
    pub fn is_demon(&self) -> Bool {
        self.is_type(CharacterType::Demon)
    }

    /// True if this player actually holds `ab` (innate from `character` or a real granted layer).
    pub fn has_ability(&self, ab: Ability) -> Bool {
        let innate = self.character.is(ab.character());
        let granted = Bool::any(
            self.abilities
                .iter()
                .map(|layer| layer.ability.is(ab) & &layer.real),
        );
        innate | granted
    }

    /// True if this player wakes up believing they have `ab` (real abilities or wake-only illusions).
    pub fn wakes_as(&self, ab: Ability) -> Bool {
        let innate = self.character.is(ab.character());
        let extra = Bool::any(self.abilities.iter().map(|layer| layer.ability.is(ab)));
        self.is_alive() & (innate | extra)
    }

    /// Returns the symbolic ability granted directly on top of `parent` across any stack depth.
    pub fn granted_ability(&self, parent: Ability) -> Sym<Ability> {
        let mut choices = Vec::new();
        for (i, child_layer) in self.abilities.iter().enumerate() {
            let has_parent = if i == 0 {
                self.character.is(parent.character())
            } else {
                self.abilities[i - 1].ability.is(parent)
            };
            for ab in child_layer.ability.values() {
                choices.push((ab, &has_parent & child_layer.ability.is(ab)));
            }
        }
        Sym::from_choices(choices)
    }

    /// In worlds where `cond` holds and this player holds `parent` at layer `d`,
    /// truncates all layers above `d` and writes `child` at layer `d + 1`
    /// (inheriting `parent_real & is_real` with fresh tokens). Passing an empty `child` revokes the grant.
    pub fn grant_ability_from(
        &mut self,
        cond: &Bool,
        parent: Ability,
        child: &Sym<Ability>,
        is_real: bool,
    ) {
        let top = self.abilities.len();
        for depth in (0..=top).rev() {
            let (has_parent, parent_real) = if depth == 0 {
                (self.character.is(parent.character()), Bool::TRUE)
            } else {
                let layer = &self.abilities[depth - 1];
                (layer.ability.is(parent), layer.real.clone())
            };
            let active = cond & &has_parent;
            if active.is_const_false() {
                continue;
            }

            let keep = !&active;
            if child.is_empty() {
                for layer in self.abilities.iter_mut().skip(depth) {
                    *layer = layer.only_when(&keep);
                }
            } else {
                for layer in self.abilities.iter_mut().skip(depth + 1) {
                    *layer = layer.only_when(&keep);
                }
                let new_layer = AbilityLayer {
                    ability: child.clone(),
                    real: if is_real { parent_real } else { Bool::FALSE },
                    tokens: TokenMap::new(),
                };
                if depth == self.abilities.len() {
                    self.abilities.push(new_layer.only_when(&active));
                } else {
                    self.abilities[depth] =
                        AbilityLayer::if_then_else(&active, &new_layer, &self.abilities[depth]);
                }
            }
        }

        while self.abilities.last().is_some_and(AbilityLayer::is_empty) {
            self.abilities.pop();
        }
    }

    /// Replaces this player's base `character` where `cond` holds (e.g. Barber swap),
    /// giving layer 0 fresh ability tokens and revoking all granted layers above it.
    pub fn replace_character(&mut self, cond: &Bool, new_char: &Sym<Character>) {
        self.character = Sym::ite(cond, new_char, &self.character);
        self.clear_base_tokens(cond);
        self.clear_granted_abilities(cond);
    }

    /// Clears layer 0's reminder tokens in worlds where `cond` holds.
    pub fn clear_base_tokens(&mut self, cond: &Bool) {
        self.base_ability_tokens = self.base_ability_tokens.only_when(&!cond);
    }

    /// Truncates granted/perceived ability layers on death where `cond` holds,
    /// preserving real layers whose ability has `works_while_dead()` (e.g. Cannibal holding Puzzlemaster).
    pub fn clear_granted_abilities_on_death(&mut self, cond: &Bool) {
        let keep_all = !cond;
        for layer in &mut self.abilities {
            let keep_while_dead = layer.real.clone()
                & layer
                    .ability
                    .matches(|ab| ab.character().works_while_dead());
            let keep = &keep_all | keep_while_dead;
            *layer = layer.only_when(&keep);
        }
        while self.abilities.last().is_some_and(AbilityLayer::is_empty) {
            self.abilities.pop();
        }
    }

    /// Truncates all granted/perceived ability layers above `character` where `cond` holds.
    pub fn clear_granted_abilities(&mut self, cond: &Bool) {
        let keep = !cond;
        for layer in &mut self.abilities {
            *layer = layer.only_when(&keep);
        }
        while self.abilities.last().is_some_and(AbilityLayer::is_empty) {
            self.abilities.pop();
        }
    }

    /// True in worlds where the layer holding `ab` has `token` set.
    pub fn has_token(&self, ab: Ability, token: Reminder) -> Bool {
        let key = (ab, token);
        let base = self.character.is(ab.character()) & self.base_ability_tokens.has(key);
        let granted = Bool::any(
            self.abilities
                .iter()
                .map(|layer| layer.ability.is(ab) & layer.tokens.has(key)),
        );
        base | granted
    }

    fn read_token<T: Copy + Eq>(
        &self,
        ab: Ability,
        token: Reminder,
        read: impl Fn(&TokenMap<(Ability, Reminder)>, (Ability, Reminder)) -> Sym<T>,
    ) -> Sym<T> {
        let key = (ab, token);
        let mut choices = Vec::new();
        let base_cond = self.character.is(ab.character());
        if !base_cond.is_const_false() {
            let sym = read(&self.base_ability_tokens, key);
            for val in sym.values() {
                choices.push((val, &base_cond & sym.is(val)));
            }
        }
        for layer in &self.abilities {
            let layer_cond = layer.ability.is(ab);
            if !layer_cond.is_const_false() {
                let sym = read(&layer.tokens, key);
                for val in sym.values() {
                    choices.push((val, &layer_cond & sym.is(val)));
                }
            }
        }
        Sym::from_choices(choices)
    }

    /// Reads a `PlayerId`-valued `token` from whichever layer holds `ab`.
    pub fn player_token(&self, ab: Ability, token: Reminder) -> Sym<PlayerId> {
        self.read_token(ab, token, TokenMap::player)
    }

    /// Reads a `Character`-valued `token` from whichever layer holds `ab`.
    pub fn character_token(&self, ab: Ability, token: Reminder) -> Sym<Character> {
        self.read_token(ab, token, TokenMap::character)
    }

    /// Sets `token` to `val` on whichever layer holds `ab` under `cond`.
    pub fn set_token(&mut self, ab: Ability, token: Reminder, cond: &Bool, val: TokenValue) {
        let key = (ab, token);
        let base_cond = cond & self.character.is(ab.character());
        if !base_cond.is_const_false() {
            self.base_ability_tokens.set(key, &base_cond, val.clone());
        }
        for layer in &mut self.abilities {
            let layer_cond = cond & layer.ability.is(ab);
            if !layer_cond.is_const_false() {
                layer.tokens.set(key, &layer_cond, val.clone());
            }
        }
    }

    /// Removes `token` from whichever layer holds `ab` under `cond`.
    pub fn remove_token(&mut self, ab: Ability, token: Reminder, cond: &Bool) {
        let key = (ab, token);
        let base_cond = cond & self.character.is(ab.character());
        if !base_cond.is_const_false() {
            self.base_ability_tokens.remove(key, &base_cond);
        }
        for layer in &mut self.abilities {
            let layer_cond = cond & layer.ability.is(ab);
            if !layer_cond.is_const_false() {
                layer.tokens.remove(key, &layer_cond);
            }
        }
    }
}
