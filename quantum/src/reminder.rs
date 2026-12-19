use crate::characters::Character;
use crate::player::PlayerId;
use crate::sat::{Bool, Sym};
use std::collections::HashMap;
use std::hash::Hash;
use strum::Display;

/// Symbolic value carried by an ability-scoped Grimoire reminder token.
#[derive(Clone, Debug)]
pub enum TokenValue {
    /// Presence flag (absent from the map means `Bool::FALSE`).
    Flag(Bool),
    /// A symbolic player target (e.g. poisoned player, Monk-protected player, Lleech host).
    Player(Sym<PlayerId>),
    /// A symbolic character token (e.g. which Townsfolk the Pixie saw).
    Character(Sym<Character>),
}

impl TokenValue {
    /// Returns a symbolic `Bool` that is true in worlds where this token is present.
    pub fn is_present(&self) -> Bool {
        match self {
            Self::Flag(b) => b.clone(),
            Self::Player(sym) => sym.matches(|_| true),
            Self::Character(sym) => sym.matches(|_| true),
        }
    }

    /// Returns `true` if this token is statically absent in every world,
    /// allowing `TokenMap` to drop dead entries.
    pub fn is_empty(&self) -> bool {
        match self {
            Self::Flag(b) => b.is_const_false(),
            Self::Player(sym) => sym.is_empty(),
            Self::Character(sym) => sym.is_empty(),
        }
    }

    /// Restricts this token so it only exists in worlds where `cond` holds.
    /// Used when placing a new token inside `when(cond, ...)` or removing one via `only_when(&!cond)`.
    pub fn only_when(&self, cond: &Bool) -> Self {
        match self {
            Self::Flag(b) => Self::Flag(b & cond),
            Self::Player(sym) => Self::Player(sym.only_when(cond)),
            Self::Character(sym) => Self::Character(sym.only_when(cond)),
        }
    }

    /// Merges two token values under `cond`: takes `then_val` in worlds where `cond` is true,
    /// and keeps `else_val` in worlds where `cond` is false.
    pub fn if_then_else(cond: &Bool, then_val: &Self, else_val: &Self) -> Self {
        match (then_val, else_val) {
            (Self::Flag(a), Self::Flag(b)) => Self::Flag(Bool::ite(cond, a, b)),
            (Self::Player(a), Self::Player(b)) => Self::Player(Sym::ite(cond, a, b)),
            (Self::Character(a), Self::Character(b)) => Self::Character(Sym::ite(cond, a, b)),
            _ => panic!("Mismatched TokenValue variants: {then_val:?} vs {else_val:?}"),
        }
    }
}

/// Symbolic map of reminder tokens scoped to a single ability instance.
#[derive(Clone, Debug)]
pub struct TokenMap<K: Copy + Eq + Hash> {
    entries: HashMap<K, TokenValue>,
}

impl<K: Copy + Eq + Hash> Default for TokenMap<K> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Copy + Eq + Hash> TokenMap<K> {
    /// Creates an empty reminder token map.
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    /// Iterates over all active `(key, value)` entries in this map.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &TokenValue)> {
        self.entries.iter()
    }

    /// Returns a symbolic `Bool` that is true in worlds where `key` is placed.
    pub fn has(&self, key: K) -> Bool {
        self.entries
            .get(&key)
            .map(TokenValue::is_present)
            .unwrap_or(Bool::FALSE)
    }

    /// Reads a `PlayerId`-valued token, returning `Sym::empty()` if unset
    /// and panicking if the token holds a non-player value.
    pub fn player(&self, key: K) -> Sym<PlayerId>
    where
        K: std::fmt::Debug,
    {
        match self.entries.get(&key) {
            Some(TokenValue::Player(sym)) => sym.clone(),
            None => Sym::empty(),
            other => panic!("{key:?} is not a Player token: {other:?}"),
        }
    }

    /// Reads a `Character`-valued token, returning `Sym::empty()` if unset
    /// and panicking if the token holds a non-character value.
    pub fn character(&self, key: K) -> Sym<Character>
    where
        K: std::fmt::Debug,
    {
        match self.entries.get(&key) {
            Some(TokenValue::Character(sym)) => sym.clone(),
            None => Sym::empty(),
            other => panic!("{key:?} is not a Character token: {other:?}"),
        }
    }

    /// Conditionally sets `key` to `val` in worlds where `cond` holds, preserving
    /// its previous value where `cond` is false.
    pub fn set(&mut self, key: K, cond: &Bool, val: TokenValue) {
        let updated = match self.entries.get(&key) {
            Some(current) => TokenValue::if_then_else(cond, &val, current),
            None => val.only_when(cond),
        };
        if updated.is_empty() {
            self.entries.remove(&key);
        } else {
            self.entries.insert(key, updated);
        }
    }

    /// Conditionally removes `key` in worlds where `cond` holds, keeping it where `!cond` holds.
    pub fn remove(&mut self, key: K, cond: &Bool) {
        if let Some(current) = self.entries.get(&key).cloned() {
            let updated = current.only_when(&!cond);
            if updated.is_empty() {
                self.entries.remove(&key);
            } else {
                self.entries.insert(key, updated);
            }
        }
    }

    /// Restricts every token in this map to worlds where `cond` holds, dropping dead entries.
    pub fn only_when(&self, cond: &Bool) -> Self {
        let mut out = Self::new();
        for (&k, v) in &self.entries {
            let restricted = v.only_when(cond);
            if !restricted.is_empty() {
                out.entries.insert(k, restricted);
            }
        }
        out
    }

    /// Merges two token maps under `cond`: takes `then_map` where `cond` holds, else `else_map`.
    pub fn if_then_else(cond: &Bool, then_map: &Self, else_map: &Self) -> Self {
        if let Some(c) = cond.as_const() {
            return if c { then_map.clone() } else { else_map.clone() };
        }
        let mut out = Self::new();
        let not_cond = !cond;
        for (&k, else_v) in &else_map.entries {
            let merged = match then_map.entries.get(&k) {
                Some(then_v) => TokenValue::if_then_else(cond, then_v, else_v),
                None => else_v.only_when(&not_cond),
            };
            if !merged.is_empty() {
                out.entries.insert(k, merged);
            }
        }
        for (&k, then_v) in &then_map.entries {
            if !else_map.entries.contains_key(&k) {
                let restricted = then_v.only_when(cond);
                if !restricted.is_empty() {
                    out.entries.insert(k, restricted);
                }
            }
        }
        out
    }
}

/// Reminder tokens owned by a specific ability instance on a player's ability stack.
///
/// Because each token lives on the ability layer that created it, losing that ability
/// (by death, Barber swap, or stack truncation) automatically removes its tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Display)]
#[strum(serialize_all = "title_case")]
pub enum Reminder {
    /// Marks an ability instance as spent or disabled (Clockmaker, Fool, Damsel, Puzzlemaster, Lleech).
    Used,
    /// Player currently poisoned/drunk by this ability (Poisoner, Pukka, Lleech, Puzzlemaster).
    Poisoned,
    /// Cannibal is self-poisoned after executing an Evil player.
    SelfPoisoned,
    /// Transient token keeping Pukka's previous victim poisoned while their death resolves.
    Dying,
    /// Player currently protected by this ability (Monk, Devil's Advocate).
    Protected,
    /// Player chosen on the previous/current night by this ability (Monk, Devil's Advocate).
    LastTarget,
    /// Active state flag (Mastermind extra day, Lleech host-pick night, Lycanthrope protection).
    Active,
    /// Gossip made a true public statement today.
    GossipTrue,
    /// Player linked to a Pixie (dies -> Pixie may gain `PixieRole`).
    PixieTarget,
    /// Townsfolk character shown to a Pixie.
    PixieRole,
    /// Pixie is currently mad as their shown `PixieRole`.
    Mad,
}
