use crate::alignment::Alignment;
use crate::characters::{Ability, Character};
use crate::game::Game;
use crate::reminder::{Reminder, TokenMap, TokenValue};
use crate::sat::Bool;
use std::fmt;

/// Concrete evaluated value of a reminder token in a `World` snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EvaluatedToken {
    Flag,
    Player(String),
    Character(Character),
}

/// Concrete evaluated layer in a player's granted/perceived ability stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvaluatedAbility {
    pub ability: Ability,
    pub real: bool,
    pub tokens: Vec<(Reminder, EvaluatedToken)>,
}

/// Concrete Grimoire assignment extracted directly from a SAT model.
#[derive(Clone, Debug)]
pub struct World {
    pub players: Vec<PlayerSnapshot>,
}

#[derive(Clone, Debug)]
pub struct PlayerSnapshot {
    pub name: String,
    pub character: Character,
    pub base_ability_tokens: Vec<(Reminder, EvaluatedToken)>,
    pub abilities: Vec<EvaluatedAbility>,
    pub alignment: Alignment,
    pub alive: bool,
}

fn eval_tokens(
    game: &Game,
    ab: Ability,
    map: &TokenMap<(Ability, Reminder)>,
) -> Vec<(Reminder, EvaluatedToken)> {
    let mut out: Vec<(Reminder, EvaluatedToken)> = map
        .iter()
        .filter_map(|(&(tok_ab, tok), val)| {
            if tok_ab != ab {
                return None;
            }
            let eval = match val {
                TokenValue::Flag(b) => game.solver.eval(b).then_some(EvaluatedToken::Flag),
                TokenValue::Player(sym) => sym
                    .eval(&game.solver)
                    .map(|id| EvaluatedToken::Player(game.player(id).name.clone())),
                TokenValue::Character(sym) => sym.eval(&game.solver).map(EvaluatedToken::Character),
            };
            eval.map(|e| (tok, e))
        })
        .collect();
    out.sort_by_key(|&(k, _)| k);
    out
}

fn format_tokens(tokens: &[(Reminder, EvaluatedToken)]) -> String {
    if tokens.is_empty() {
        return String::new();
    }
    let list: Vec<String> = tokens
        .iter()
        .map(|(k, val)| match val {
            EvaluatedToken::Flag => k.to_string(),
            EvaluatedToken::Player(name) => format!("{k}: {name}"),
            EvaluatedToken::Character(c) => format!("{k}: {c}"),
        })
        .collect();
    format!(" ({})", list.join(", "))
}

impl World {
    /// Extracts a concrete valid Grimoire snapshot from `game`, if one exists.
    pub fn sample(game: &mut Game) -> Option<Self> {
        Self::sample_under(game, &[])
    }

    /// Extracts a concrete valid Grimoire from `game` where `condition` holds
    /// (e.g. "a world where Alice is the Drunk" or "where Bob is still alive").
    pub fn sample_where(game: &mut Game, condition: Bool) -> Option<Self> {
        Self::sample_under(game, &[&condition])
    }

    /// Extracts a concrete valid Grimoire from `game` where all `assumptions` hold.
    pub fn sample_under(game: &mut Game, assumptions: &[&Bool]) -> Option<Self> {
        if !game.solver.solve_assuming(assumptions) {
            return None;
        }
        let players = game
            .players
            .iter()
            .map(|pl| {
                let character = pl.character.eval(&game.solver).expect("character assigned");
                let alive = game.solver.eval(&pl.alive);
                let base_ability_tokens =
                    eval_tokens(game, character.ability(), &pl.base_ability_tokens);
                let abilities = pl
                    .abilities
                    .iter()
                    .filter_map(|layer| {
                        let ab = layer.ability.eval(&game.solver)?;
                        Some(EvaluatedAbility {
                            ability: ab,
                            real: game.solver.eval(&layer.real),
                            tokens: eval_tokens(game, ab, &layer.tokens),
                        })
                    })
                    .collect();
                PlayerSnapshot {
                    name: pl.name.clone(),
                    character,
                    base_ability_tokens,
                    abilities,
                    alignment: pl.alignment,
                    alive,
                }
            })
            .collect();

        Some(Self { players })
    }
}

impl fmt::Display for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for p in &self.players {
            let status = if p.alive { "Alive" } else { "Dead " };
            let mut chain = format!("{}{}", p.character, format_tokens(&p.base_ability_tokens));
            for layer in &p.abilities {
                let star = if layer.real { "" } else { "*" };
                chain.push_str(&format!(
                    " -> {}{star}{}",
                    layer.ability,
                    format_tokens(&layer.tokens)
                ));
            }
            writeln!(f, "  {:10} [{:4}] {status}  {chain}", p.name, p.alignment)?;
        }
        Ok(())
    }
}
