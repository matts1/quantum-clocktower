use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::Day;
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::Bool;

/// Puzzlemaster: 1 Townsfolk player is drunk, even if you die. If you guess (once) who it is,
/// learn the Demon player, but guess wrong & get false info.
pub struct Puzzlemaster;

impl CharacterBehavior for Puzzlemaster {
    const TYPE: CharacterType = CharacterType::Outsider;
    const WORKS_WHILE_DEAD: bool = true;

    fn on_ability_init(game: &mut Game, player: PlayerId) {
        let candidates: Vec<PlayerId> = game
            .player_ids()
            .filter(|&q| !game.player(q).is_townsfolk().is_const_false())
            .collect();
        let target = game.fresh_choice(&candidates);
        // Custom rule (character_reference.md): the puzzle-drunk player must be a Townsfolk.
        game.require(target.satisfies(|q| game.player(q).is_townsfolk()));
        game.place_player_token(player, Ability::Puzzlemaster, Reminder::Poisoned, &target);
    }

    fn day(game: &mut Game, day: &Day) {
        for &(guesser, guessed_drunk, learned_demon) in day.puzzle_guesses() {
            // Quantum rule (character_reference.md): a player may puzzle-guess as long as they
            // are not dead in *every* world; guessing while dead in *some* worlds does not lock
            // them into being alive.
            let alive = game.player(guesser).is_alive();
            if !game.solver.solve_assuming(&[&alive]) {
                game.forbid(Bool::TRUE);
                continue;
            }

            let has_pm = game.player(guesser).has_ability(Ability::Puzzlemaster);
            let unused = !game
                .player(guesser)
                .has_token(Ability::Puzzlemaster, Reminder::Used);
            game.require(&has_pm & &unused);

            game.when(has_pm & unused, |g| {
                g.use_ability(guesser, Ability::Puzzlemaster, |g, succeeded| {
                    let guessed_correctly = g
                        .player(guesser)
                        .player_token(Ability::Puzzlemaster, Reminder::Poisoned)
                        .is(guessed_drunk);
                    let normal_outcome = guessed_correctly.iff(&g.player(learned_demon).is_demon());
                    // Correct guess -> learns the Demon; wrong guess -> learns a non-Demon.
                    g.when(succeeded, |g| g.require(normal_outcome.clone()));
                    g.when(!normal_outcome, |g| g.mark_abnormal(guesser));
                });
                // Spend the one-time guess across all worlds (including dead worlds) so a player
                // cannot guess again tomorrow to probe whether they are alive.
                g.place_token(guesser, Ability::Puzzlemaster, Reminder::Used);
            });
        }
    }
}

impl Game {
    /// True if `p` is currently drunk due to a Puzzlemaster ability (works even while the
    /// Puzzlemaster is dead, paused while the Puzzlemaster is droisoned), given `droisoned`.
    pub fn puzzlemaster_drunks(&self, p: PlayerId, droisoned: &[Bool]) -> Bool {
        self.any_player(|q| {
            self.works_with(q, Ability::Puzzlemaster, droisoned)
                & self
                    .player(q)
                    .player_token(Ability::Puzzlemaster, Reminder::Poisoned)
                    .is(p)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::Analysis;
    use crate::characters::{Ability, Character::*};
    use crate::reminder::Reminder;
    use crate::testutil::TestGame;

    #[test]
    fn puzzlemaster_drunks_a_townsfolk_and_persists_after_death() {
        let (mut g, [pm, empath]) = TestGame::new([Puzzlemaster, Empath], 6);
        let demon = g.player(GenericDemon);
        let minion = g.player(GenericMinion);
        let [t1, t2] = g.players(GenericTown);

        // Night 1: Empath learns true 0, so any Townsfolk (never PM, Minion, or Demon) may be drunk.
        g.night(|n| {
            n.learn_number(empath, 0);
        }).unwrap();
        let drunk_sym = g
            .game
            .player(pm)
            .player_token(Ability::Puzzlemaster, Reminder::Poisoned);
        let possible = Analysis::possible_values(&mut g, &drunk_sym);
        assert_eq!(possible.len(), 3);
        assert!(possible.contains(&empath));
        assert!(possible.contains(&t1));
        assert!(possible.contains(&t2));
        assert!(!possible.contains(&pm));
        assert!(!possible.contains(&demon));
        assert!(!possible.contains(&minion));

        // Night 2: Empath receiving an impossible number (3) forces Empath to be the puzzle-drunk.
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        assert_eq!(Analysis::possible_values(&mut g, &drunk_sym), vec![empath]);

        // Execute Puzzlemaster -> Empath STILL stays puzzle-drunk even though Puzzlemaster died!
        g.day(|d| {
            d.execute(pm);
        }).unwrap();
        g.assert_dead(pm);
        let empath_droisoned = g.droisoned(empath);
        g.assert_true(&empath_droisoned);
        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
    }

    #[test]
    fn puzzlemaster_correct_guess_learns_demon_and_rejects_non_demon() {
        let (mut g, [pm, empath]) = TestGame::new([Puzzlemaster, Empath], 6);
        let demon = g.player(GenericDemon);

        // Force Empath to be the puzzle-drunk.
        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        g.day(|d| {
            d.puzzle_guess(pm, empath, demon);
        }).unwrap();
    }

    #[test]
    fn puzzlemaster_correct_guess_cannot_learn_non_demon() {
        let (mut g, [pm, empath]) = TestGame::new([Puzzlemaster, Empath], 6);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        assert!(g.day(|d| {
            d.puzzle_guess(pm, empath, t1);
        }).is_err());
    }

    #[test]
    fn puzzlemaster_wrong_guess_learns_non_demon() {
        let (mut g, [pm, empath]) = TestGame::new([Puzzlemaster, Empath], 6);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        g.day(|d| {
            d.puzzle_guess(pm, t1, pm);
        }).unwrap();
    }

    #[test]
    fn puzzlemaster_wrong_guess_cannot_learn_demon() {
        let (mut g, [pm, empath]) = TestGame::new([Puzzlemaster, Empath], 6);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        assert!(g.day(|d| {
            d.puzzle_guess(pm, t1, demon);
        }).is_err());
    }

    #[test]
    fn puzzlemaster_guess_is_once_per_game() {
        let (mut g, [pm, empath]) = TestGame::new([Puzzlemaster, Empath], 6);
        let demon = g.player(GenericDemon);

        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        g.day(|d| {
            d.puzzle_guess(pm, empath, demon);
        }).unwrap();

        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        assert!(g.day(|d| {
            d.puzzle_guess(pm, empath, demon);
        }).is_err());
    }

    #[test]
    fn poisoned_puzzlemaster_can_learn_arbitrary_player_and_spends_guess() {
        let (mut g, [pm, empath, poisoner]) = TestGame::new([Puzzlemaster, Empath, Poisoner], 6);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        // Poisoner poisons Puzzlemaster on Night 1 -> Puzzlemaster is poisoned on Day 1,
        // so puzzle-drunk is temporarily healthy (Empath neighbors Puzzlemaster & Poisoner -> 1 evil)
        // AND guess can learn arbitrary info while still spending.
        g.night(|n| {
            n.point(poisoner, pm);
            n.learn_number(empath, 1);
        }).unwrap();
        let empath_droisoned = g.droisoned(empath);
        g.assert_false(&empath_droisoned);

        g.day(|d| {
            // Guessing the Demon as puzzle-drunk (always wrong) yet learning the Demon is allowed when poisoned!
            d.puzzle_guess(pm, demon, demon);
        }).unwrap();

        // Next day (after Poisoner moves off Puzzlemaster): cannot guess a second time.
        g.night(|n| {
            n.point(poisoner, t1);
            n.learn_number(empath, 3);
        }).unwrap();
        assert!(g.day(|d| {
            d.puzzle_guess(pm, empath, demon);
        }).is_err());
    }

    #[test]
    fn non_puzzlemaster_cannot_guess() {
        let (mut g, [pm]) = TestGame::new([Puzzlemaster], 6);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        assert!(g.day(|d| {
            d.puzzle_guess(t1, t1, pm);
        }).is_err());
    }

    #[test]
    fn concretely_dead_puzzlemaster_cannot_guess() {
        let (mut g, [pm]) = TestGame::new([Puzzlemaster], 6);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(pm);
        }).unwrap();
        g.assert_dead(pm);
        g.night(|_| {}).unwrap();
        assert!(g.day(|d| {
            d.puzzle_guess(pm, t1, t1);
        }).is_err());
    }

    #[test]
    fn puzzlemaster_guess_in_alive_dead_superposition_does_not_collapse_dead_worlds() {
        let (mut g, [pm, gossip, empath]) = TestGame::new([Puzzlemaster, Gossip, Empath], 6);

        // Force Empath to be the puzzle-drunk.
        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        // Night 2: Gossip kills 1 of the 6 alive players -> PM is alive in some worlds, dead in others.
        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        let pm_alive = g.game.player(pm).is_alive();
        assert!(g.solver.solve_assuming(&[&pm_alive]));
        assert!(g.solver.solve_assuming(&[&!pm_alive.clone()]));

        // Day 2: PM makes a correct guess and learns a non-Demon (gossip)!
        // In alive worlds this is impossible (sober correct guess must learn Demon),
        // while in dead worlds PM has no guessing ability so dead worlds remain valid!
        g.day(|d| {
            d.puzzle_guess(pm, empath, gossip);
        }).unwrap();
        g.assert_dead(pm);
        let pm_abnormal = g.game.player(pm).abnormal_today.clone();
        g.assert_false(&pm_abnormal);
    }

    #[test]
    fn puzzlemaster_drunk_persists_after_barber_swap_into_non_townsfolk() {
        // 9 players = 2 Outsiders (Puzzlemaster + Barber).
        let (mut g, [_pm, barber, empath]) = TestGame::new([Puzzlemaster, Barber, Empath], 9);
        let demon = g.player(GenericDemon);
        let minion = g.player(GenericMinion);

        // Night 1: Empath receives impossible 3 -> Empath (seat 3) is definitely puzzle-drunk.
        g.night(|n| {
            n.learn_number(empath, 3);
        }).unwrap();
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        // Night 2: Demon swaps Empath (Townsfolk) with Minion -> seat 3 is now GenericMinion,
        // NOT a Townsfolk, yet seat 3 MUST remain puzzle-drunk!
        g.night(|n| {
            n.barber_swap(demon, empath, minion);
            n.learn_number(minion, 1); // minion became Empath, sits between GenericTown and Demon -> 1
        }).unwrap();
        let seat3_drunk = g.droisoned(empath);
        g.assert_true(&seat3_drunk);
    }
}
