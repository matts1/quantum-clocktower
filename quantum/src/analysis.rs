use crate::characters::Character;
use crate::game::Game;
use crate::player::{AbilityLayer, PlayerId};
use crate::reminder::TokenMap;
use crate::sat::{Bool, Sym};
use std::collections::BTreeSet;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LifeStatus {
    Alive,
    Dead,
    Unknown,
}

/// Result of iteratively narrowing a `Game` after a phase.
#[derive(Clone, Debug)]
pub struct Analysis {
    pub players: Vec<PlayerAnalysis>,
    pub sat_calls: usize,
}

#[derive(Clone, Debug)]
pub struct PlayerAnalysis {
    pub id: PlayerId,
    pub name: String,
    pub possible_characters: Vec<Character>,
    pub status: LifeStatus,
}

impl Analysis {
    /// Narrows `game` in-place after the current phase:
    /// 1. Finds every still-possible character and alive/dead status for each player.
    /// 2. Learns impossible `(player, character)` and life statuses as unit clauses in
    ///    CaDiCaL AND prunes them (plus dead ability stack layers) from `Player`.
    pub fn narrow(game: &mut Game) -> Option<Self> {
        Self::analyze(game, &[], true)
    }

    /// Computes every player's possible characters and life status under `assumptions` without
    /// modifying `game` or asserting permanent solver constraints. Returns `None` if `assumptions`
    /// are inconsistent with the current game state.
    pub fn under(game: &mut Game, assumptions: &[&Bool]) -> Option<Self> {
        Self::analyze(game, assumptions, false)
    }

    fn analyze(game: &mut Game, assumptions: &[&Bool], commit: bool) -> Option<Self> {
        let n = game.players.len();
        let mut sat_calls = 1;
        if !game.solver.solve_assuming(assumptions) {
            return None;
        }

        let mut possible_chars: Vec<BTreeSet<Character>> = vec![BTreeSet::new(); n];
        let mut can_be_alive = vec![false; n];
        let mut can_be_dead = vec![false; n];
        let mut layer_active: Vec<Vec<bool>> = game
            .players
            .iter()
            .map(|pl| vec![false; pl.abilities.len()])
            .collect();
        Self::harvest_model(
            game,
            &mut possible_chars,
            &mut can_be_alive,
            &mut can_be_dead,
            &mut layer_active,
        );

        let solve_extra = |game: &mut Game, extra: &Bool, sat_calls: &mut usize| -> bool {
            *sat_calls += 1;
            let mut query = Vec::with_capacity(assumptions.len() + 1);
            query.extend_from_slice(assumptions);
            query.push(extra);
            game.solver.solve_assuming(&query)
        };

        for p in 0..n {
            let candidates: Vec<Character> = game.players[p].character.values().collect();
            for ch in candidates {
                if possible_chars[p].contains(&ch) {
                    continue;
                }
                let bit = game.players[p].character.is(ch);
                if solve_extra(game, &bit, &mut sat_calls) {
                    Self::harvest_model(
                        game,
                        &mut possible_chars,
                        &mut can_be_alive,
                        &mut can_be_dead,
                        &mut layer_active,
                    );
                } else if commit {
                    game.solver.assert_false(&bit);
                }
            }
        }

        for p in 0..n {
            let alive = game.players[p].alive.clone();
            if !can_be_alive[p] {
                if solve_extra(game, &alive, &mut sat_calls) {
                    Self::harvest_model(
                        game,
                        &mut possible_chars,
                        &mut can_be_alive,
                        &mut can_be_dead,
                        &mut layer_active,
                    );
                } else if commit {
                    game.solver.assert_false(&alive);
                }
            }
            if !can_be_dead[p] {
                let dead = !&alive;
                if solve_extra(game, &dead, &mut sat_calls) {
                    Self::harvest_model(
                        game,
                        &mut possible_chars,
                        &mut can_be_alive,
                        &mut can_be_dead,
                        &mut layer_active,
                    );
                } else if commit {
                    game.solver.assert_true(&alive);
                }
            }
        }

        if commit {
            for p in 0..n {
                let num_layers = game.players[p].abilities.len();
                for d in 0..num_layers {
                    if layer_active[p][d] {
                        continue;
                    }
                    let any = game.players[p].abilities[d].ability.is_some();
                    if solve_extra(game, &any, &mut sat_calls) {
                        Self::harvest_model(
                            game,
                            &mut possible_chars,
                            &mut can_be_alive,
                            &mut can_be_dead,
                            &mut layer_active,
                        );
                    } else {
                        game.solver.assert_false(&any);
                    }
                }
            }

            for p in 0..n {
                let allowed = &possible_chars[p];
                if allowed.len() == 1 {
                    let only = *allowed.iter().next().unwrap();
                    let bit = game.players[p].character.is(only);
                    game.solver.assert_true(&bit);
                    game.players[p].character = Sym::constant(only);
                } else {
                    game.players[p].character.retain(|c| allowed.contains(&c));
                }

                if can_be_alive[p] && !can_be_dead[p] {
                    game.players[p].alive = Bool::TRUE;
                } else if can_be_dead[p] && !can_be_alive[p] {
                    game.players[p].alive = Bool::FALSE;
                }

                for (layer, &active) in game.players[p]
                    .abilities
                    .iter_mut()
                    .zip(&layer_active[p])
                {
                    if !active {
                        *layer = AbilityLayer {
                            ability: Sym::empty(),
                            real: Bool::FALSE,
                            tokens: TokenMap::new(),
                        };
                    }
                }
                while game.players[p].abilities.last().is_some_and(AbilityLayer::is_empty) {
                    game.players[p].abilities.pop();
                }
            }
        }

        let players = (0..n)
            .map(|p| {
                let status = match (can_be_alive[p], can_be_dead[p]) {
                    (true, false) => LifeStatus::Alive,
                    (false, true) => LifeStatus::Dead,
                    _ => LifeStatus::Unknown,
                };
                PlayerAnalysis {
                    id: PlayerId::from_index(p),
                    name: game.players[p].name.clone(),
                    possible_characters: possible_chars[p].iter().copied().collect(),
                    status,
                }
            })
            .collect();

        Some(Self { players, sat_calls })
    }

    /// Looks up the analysis entry for `id`.
    pub fn player(&self, id: PlayerId) -> &PlayerAnalysis {
        &self.players[id.index()]
    }

    /// Returns all values of `sym` satisfiable in at least one consistent world of `game`.
    pub fn possible_values<T: Copy + Eq>(game: &mut Game, sym: &Sym<T>) -> Vec<T> {
        Self::possible_values_where(game, sym, &Bool::TRUE)
    }

    /// Returns all values of `sym` satisfiable in worlds of `game` where `condition` holds.
    pub fn possible_values_where<T: Copy + Eq>(
        game: &mut Game,
        sym: &Sym<T>,
        condition: &Bool,
    ) -> Vec<T> {
        let mut found = Vec::new();
        for val in sym.values() {
            if found.contains(&val) {
                continue;
            }
            let bit = sym.is(val);
            if game.solver.solve_assuming(&[condition, &bit]) {
                found.push(val);
                if let Some(eval_val) = sym.eval(&game.solver) {
                    if !found.contains(&eval_val) {
                        found.push(eval_val);
                    }
                }
            }
        }
        found
    }

    fn harvest_model(
        game: &Game,
        possible_chars: &mut [BTreeSet<Character>],
        can_be_alive: &mut [bool],
        can_be_dead: &mut [bool],
        layer_active: &mut [Vec<bool>],
    ) {
        for (p, pl) in game.players.iter().enumerate() {
            if let Some(ch) = pl.character.eval(&game.solver) {
                possible_chars[p].insert(ch);
            }
            if game.solver.eval(&pl.alive) {
                can_be_alive[p] = true;
            } else {
                can_be_dead[p] = true;
            }
            for (d, layer) in pl.abilities.iter().enumerate() {
                if layer.ability.eval(&game.solver).is_some() {
                    layer_active[p][d] = true;
                }
            }
        }
    }
}

impl fmt::Display for Analysis {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for p in &self.players {
            let icon = match p.status {
                LifeStatus::Alive => "  ",
                LifeStatus::Dead => "💀",
                LifeStatus::Unknown => "❓",
            };
            let roles: Vec<String> = p.possible_characters.iter().map(ToString::to_string).collect();
            writeln!(f, "  {icon} {:10}: {}", p.name, roles.join(", "))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::Character::*;
    use crate::script::Script;

    #[test]
    fn under_narrows_without_mutating_game() {
        let script = Script::new(&[Clockmaker, Empath, GenericTown, Drunk, GenericMinion, GenericDemon]);
        let mut b = Game::builder(script);
        let _demon = b.demon("Demon", []);
        let _minion = b.minion("Minion");
        let alice = b.good("Alice");
        let bob = b.good("Bob");
        let _carol = b.good("Carol");
        let _dave = b.good("Dave");
        let mut g = b.build();

        // Alice and Bob both learn 1 -> either can be Drunk (1 Outsider in 6p).
        let n1 = g
            .night_internal(|n| {
                n.learn_number(alice, 1);
                n.learn_number(bob, 1);
            })
            .unwrap()
            .analysis;
        assert!(n1.player(alice).possible_characters.contains(&Drunk));
        assert!(n1.player(bob).possible_characters.contains(&Drunk));

        // Under "Alice is Drunk", Bob cannot also be Drunk (unique).
        let alice_drunk = g.player(alice).character.is(Drunk);
        let under_alice = Analysis::under(&mut g, &[&alice_drunk]).unwrap();
        assert_eq!(under_alice.player(alice).possible_characters, vec![Drunk]);
        assert!(!under_alice.player(bob).possible_characters.contains(&Drunk));

        // Under an impossible conjunction ("Alice is Drunk AND Bob is Drunk"), returns None.
        let bob_drunk = g.player(bob).character.is(Drunk);
        assert!(Analysis::under(&mut g, &[&alice_drunk, &bob_drunk]).is_none());

        // Original game state is untouched: Bob can still be Drunk!
        let under_bob = Analysis::under(&mut g, &[&bob_drunk]).unwrap();
        assert_eq!(under_bob.player(bob).possible_characters, vec![Drunk]);
        assert!(!under_bob.player(alice).possible_characters.contains(&Drunk));
    }
}
