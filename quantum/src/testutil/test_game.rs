use crate::alignment::Alignment;
use crate::characters::{Character, CharacterType};
use crate::events::{Day, Night};
use crate::game::{Game, InconsistentError, PhaseOutcome};
use crate::player::{PlayerId, StartingRole};
use crate::sat::Bool;
use crate::script::Script;
use std::ops::{Deref, DerefMut};

/// Convenience test wrapper around `Game` that tracks forced/auto-filled seats so tests
/// can look up players by `Character` (including `Generic*` roles) via `g.player(...)`.
pub struct TestGame {
    pub game: Game,
    forced: Vec<Character>,
    seating: Vec<StartingRole>,
}

impl Deref for TestGame {
    type Target = Game;

    fn deref(&self) -> &Game {
        &self.game
    }
}

impl DerefMut for TestGame {
    fn deref_mut(&mut self) -> &mut Game {
        &mut self.game
    }
}

impl TestGame {
    /// Creates a `num_players`-player test game with leading seats forced to `forced`,
    /// filling remaining seats with unforced `Good`, `Minion`, and `Demon` slots on a
    /// script containing `forced` plus the four `Generic*` no-op roles.
    ///
    /// Returns the `TestGame` together with the `PlayerId`s of the `forced` seats.
    pub fn new<const N: usize>(
        forced: [Character; N],
        num_players: usize,
    ) -> (Self, [PlayerId; N]) {
        Self::new_with_out_of_play(forced, &[], num_players)
    }

    /// Like `TestGame::new`, also placing `out_of_play` characters on the script and constraining
    /// them not to be in play (useful for `Drunk` and `Pixie` out-of-play Townsfolk tests).
    pub fn new_with_out_of_play<const N: usize>(
        forced: [Character; N],
        out_of_play: &[Character],
        num_players: usize,
    ) -> (Self, [PlayerId; N]) {
        let mut script_roles: Vec<Character> = Vec::new();
        for &ch in forced
            .iter()
            .chain(out_of_play.iter())
            .chain(&[
                Character::GenericTown,
                Character::GenericOutsider,
                Character::GenericMinion,
                Character::GenericDemon,
            ])
        {
            if !script_roles.contains(&ch) {
                script_roles.push(ch);
            }
        }
        let script = Script::new(&script_roles);

        let demons = forced
            .iter()
            .filter(|c| c.character_type() == CharacterType::Demon)
            .count();
        assert!(demons <= 1, "Provided {demons} Demons, expected at most 1");
        let missing_demons = 1 - demons;

        let expected_minions = match num_players {
            5..=9 => 1,
            10..=12 => 2,
            _ => 3,
        };
        let minions = forced
            .iter()
            .filter(|c| c.character_type() == CharacterType::Minion)
            .count();
        assert!(
            minions <= expected_minions,
            "Provided {minions} Minions for a {num_players}-player game (expected at most {expected_minions})"
        );
        let missing_minions = expected_minions - minions;

        let total_fixed = forced.len() + missing_demons + missing_minions;
        assert!(
            total_fixed <= num_players,
            "Provided {} roles (plus {missing_minions} Minion(s) and {missing_demons} Demon) for a {num_players}-player game",
            forced.len()
        );
        let missing_good = num_players - total_fixed;

        let mut seating: Vec<StartingRole> = forced
            .iter()
            .map(|ch| match ch.character_type() {
                CharacterType::Demon => StartingRole::Demon { bluffs: Vec::new() },
                CharacterType::Minion => StartingRole::Minion,
                CharacterType::Townsfolk | CharacterType::Outsider => StartingRole::Good,
            })
            .collect();
        seating.extend(std::iter::repeat_n(StartingRole::Good, missing_good));
        seating.extend(std::iter::repeat_n(StartingRole::Minion, missing_minions));
        seating.extend(std::iter::repeat_n(
            StartingRole::Demon { bluffs: Vec::new() },
            missing_demons,
        ));

        let names: Vec<String> = (1..=num_players).map(|s| format!("P{s}")).collect();
        let setup: Vec<(&str, StartingRole)> = names
            .iter()
            .zip(seating.iter().cloned())
            .map(|(name, role)| (name.as_str(), role))
            .collect();

        let mut game = Game::new(script, &setup);
        for (i, &ch) in forced.iter().enumerate() {
            let is_ch = game.player(PlayerId::from_index(i)).character.is(ch);
            game.require(is_ch);
        }
        for &ch in out_of_play {
            game.set_in_play(ch, false);
        }

        let ids = std::array::from_fn(PlayerId::from_index);
        (
            Self {
                game,
                forced: forced.to_vec(),
                seating,
            },
            ids,
        )
    }

    /// Returns the first seat matching `ch` (checking forced seats first, then auto-filled
    /// `Generic*` seats).
    pub fn player(&self, ch: Character) -> PlayerId {
        self.matching_players(ch)
            .next()
            .unwrap_or_else(|| panic!("No player matching {ch} in TestGame"))
    }

    /// Returns the first `N` seats matching `ch`.
    pub fn players<const N: usize>(&self, ch: Character) -> [PlayerId; N] {
        let found: Vec<PlayerId> = self.matching_players(ch).take(N).collect();
        assert_eq!(
            found.len(),
            N,
            "Expected at least {N} players matching {ch}, found {}",
            found.len()
        );
        std::array::from_fn(|i| found[i])
    }

    fn matching_players(&self, ch: Character) -> impl Iterator<Item = PlayerId> + '_ {
        self.seating.iter().enumerate().filter_map(move |(i, role)| {
            let matches = if i < self.forced.len() {
                self.forced[i] == ch
            } else {
                match ch {
                    Character::GenericDemon => matches!(role, StartingRole::Demon { .. }),
                    Character::GenericMinion => matches!(role, StartingRole::Minion),
                    Character::GenericTown | Character::GenericOutsider => {
                        matches!(role, StartingRole::Good)
                    }
                    _ => false,
                }
            };
            matches.then(|| PlayerId::from_index(i))
        })
    }

    /// Runs a Night phase with full status resolution and narrowing, without printing status.
    pub fn night(
        &mut self,
        build: impl FnOnce(&mut Night),
    ) -> Result<PhaseOutcome, InconsistentError> {
        self.game.night_internal(build)
    }

    /// Runs a Day phase with full status resolution and narrowing, without printing status.
    pub fn day<'a>(
        &mut self,
        build: impl FnOnce(&mut Day<'a>),
    ) -> Result<PhaseOutcome, InconsistentError> {
        self.game.day_internal(build)
    }

    /// Asserts that `cond` holds in every consistent world (and at least one world exists).
    pub fn assert_true(&mut self, cond: &Bool) {
        assert!(self.solver.solve(), "expected consistent game, got UNSAT");
        assert!(
            !self.solver.solve_assuming(&[&!cond]),
            "expected condition to hold in all worlds, but found a counterexample"
        );
    }

    /// Asserts that `cond` is false in every consistent world (and at least one world exists).
    pub fn assert_false(&mut self, cond: &Bool) {
        assert!(self.solver.solve(), "expected consistent game, got UNSAT");
        assert!(
            !self.solver.solve_assuming(&[cond]),
            "expected condition to be impossible, but found a satisfying world"
        );
    }

    /// Asserts that player `p` is alive in every consistent world.
    pub fn assert_alive(&mut self, p: PlayerId) {
        let alive = self.game.player(p).is_alive();
        self.assert_true(&alive);
    }

    /// Asserts that player `p` is dead in every consistent world.
    pub fn assert_dead(&mut self, p: PlayerId) {
        let alive = self.game.player(p).is_alive();
        self.assert_false(&alive);
    }

    /// Asserts that `team` has won in every consistent world (no ongoing or opposing-win worlds remain).
    pub fn assert_wins(&mut self, team: Alignment) {
        let other = match team {
            Alignment::Good => Alignment::Evil,
            Alignment::Evil => Alignment::Good,
        };
        assert!(self.can_win(team), "expected {team} to win");
        assert!(
            !self.can_win(other),
            "expected only {team} to win, but {other} can also win"
        );
        assert!(
            !self.can_be_ongoing(),
            "expected game over ({team} win), but ongoing worlds still exist"
        );
    }

    /// Asserts that the game is still ongoing and neither team has won in any world.
    pub fn assert_ongoing(&mut self) {
        assert!(self.can_be_ongoing(), "expected game to still be ongoing");
        assert!(!self.can_win(Alignment::Good), "unexpected Good win");
        assert!(!self.can_win(Alignment::Evil), "unexpected Evil win");
    }
}
