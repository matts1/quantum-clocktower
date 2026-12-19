use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Sym;

/// Mathematician: Each night, you learn how many players' abilities worked abnormally
/// (since dawn) due to another character's ability.
pub struct Mathematician;

impl CharacterBehavior for Mathematician {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        game.use_ability(p, Ability::Mathematician, |g, succeeded| {
            g.expect_number(p, Ability::Mathematician, &succeeded, Game::math_number);
        });
    }
}

impl Game {
    /// Symbolic count of players whose abilities worked abnormally since dawn due to another
    /// character's ability (including the official Drunk jinx and protections blocking kills or
    /// effects, excluding Cannibal self-poisoning and the Mathematician itself).
    pub fn math_number(&self) -> Sym<usize> {
        self.count_players(|q| self.player(q).abnormal_today.clone())
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::game::Game;
    use crate::testutil::TestGame;

    fn assert_math(g: &mut Game, expected: usize) {
        let eq = g.math_number().is(expected);
        assert!(
            g.solver.solve_assuming(&[&eq]),
            "expected mathematician_number == {expected} to be possible"
        );
        assert!(
            !g.solver.solve_assuming(&[&!eq]),
            "expected mathematician_number == {expected} to be forced"
        );
    }

    /// Wake, info-learning, poisoned, and Vortox behavior of the Mathematician character itself.
    mod wake {
        use super::*;

        #[test]
        fn learns_exact_abnormal_count() {
            let (mut g, [math, empath, poisoner]) =
                TestGame::new([Mathematician, Empath, Poisoner], 5);

            // Empath (seat 2) neighbors Mathematician (Good) & Poisoner (Evil) -> true is 1.
            g.night(|n| {
                n.point(poisoner, empath);
                n.learn_number(empath, 0);
                n.learn_number(math, 1);
            }).unwrap();
        }

        #[test]
        fn rejects_wrong_count_when_sober() {
            let (mut g, [math, empath]) = TestGame::new([Mathematician, Empath], 5);

            assert!(g.night(|n| {
                n.learn_number(empath, 0);
                n.learn_number(math, 1);
            }).is_err());
        }

        #[test]
        fn must_wake_each_night() {
            let (mut g, [_math]) = TestGame::new([Mathematician], 5);
            assert!(g.night(|_| {}).is_err());
        }

        #[test]
        fn poisoned_can_receive_false_count() {
            let (mut g, [math, poisoner]) = TestGame::new([Mathematician, Poisoner], 5);

            g.night(|n| {
                n.point(poisoner, math);
                n.learn_number(math, 3);
            }).unwrap();
        }

        #[test]
        fn under_vortox_rejects_true_count_and_does_not_count_itself() {
            let (mut g, [math, empath, cm, _vortox]) =
                TestGame::new([Mathematician, Empath, Clockmaker, Vortox], 5);

            // Empath & Clockmaker both get false info -> true Math count is 2 (not 3).
            assert!(g.night(|n| {
                n.learn_number(empath, 1);
                n.learn_number(cm, 2);
                n.learn_number(math, 2);
            }).is_err());
        }

        #[test]
        fn under_vortox_accepts_false_count() {
            let (mut g, [math, empath, cm, _vortox]) =
                TestGame::new([Mathematician, Empath, Clockmaker, Vortox], 5);

            g.night(|n| {
                n.learn_number(empath, 1);
                n.learn_number(cm, 2);
                n.learn_number(math, 0);
            }).unwrap();
        }
    }

    // --- Large multi-character group tests (0 vs high simultaneous counts) ---

    #[test]
    fn lots_of_abilities_working_normally_gives_zero() {
        // 13 players: Clockmaker(1), TeaLady(2), Empath(3), Undertaker(4), Pixie(5), Gambler(6),
        // Monk(7), Lycanthrope(8), Fool(9), DevilsAdvocate(10), Poisoner(11), GenericMinion(12), Lleech(13).
        // True Clockmaker distance is 1 (seats 12-13); Empath sits between TeaLady and Undertaker (0).
        let (mut g, [cm, _tl, empath, ut, pixie, gambler, monk, lycan, fool, da, poisoner, lleech]) =
            TestGame::new(
                [
                    Clockmaker,
                    TeaLady,
                    Empath,
                    Undertaker,
                    Pixie,
                    Gambler,
                    Monk,
                    Lycanthrope,
                    Fool,
                    DevilsAdvocate,
                    Poisoner,
                    Lleech,
                ],
                13,
            );
        let minion = g.player(GenericMinion);

        // Night 1: Lleech hosts minion (no Townsfolk poisoned), Poisoner poisons minion, DA picks cm,
        // Pixie learns in-play Empath, Empath learns true 0, Clockmaker learns true 1 -> 0!
        g.night(|n| {
            n.point(lleech, minion);
            n.point(poisoner, minion);
            n.point(da, cm);
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 0);
            n.learn_number(cm, 1);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 1: Sober Fool survives execution (game rule -> 0).
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g.assert_alive(fool);
        assert_math(&mut g, 0);

        // Night 2: Monk protects empath (unattacked), DA protects ut, Gambler guesses right,
        // Lycanthrope picks Evil poisoner, Lleech attacks self (own host saves -> 0!), Empath true 0 -> 0!
        g.night(|n| {
            n.point(poisoner, minion);
            n.point(monk, empath);
            n.point(da, ut);
            n.gamble(gambler, lleech, Lleech);
            n.point(lycan, poisoner);
            n.point(lleech, lleech);
            n.learn_number(empath, 0);
        }).unwrap();
        g.assert_alive(lleech);
        assert_math(&mut g, 0);

        // Day 2: Sober DA saves Undertaker from execution (game rule -> 0).
        g.day(|d| {
            d.execute(ut);
        }).unwrap();
        g.assert_alive(ut);
        assert_math(&mut g, 0);

        // Night 3: Lycanthrope picks Evil and Lleech kills Gambler; all abilities work normally -> 0.
        g.night(|n| {
            n.point(poisoner, minion);
            n.point(monk, empath);
            n.point(da, cm);
            n.gamble(gambler, lleech, Lleech);
            n.point(lycan, poisoner);
            n.point(lleech, gambler);
            n.learn_number(empath, 0);
        }).unwrap();
        g.assert_dead(gambler);
        assert_math(&mut g, 0);

        // Day 3: Sober Tea Lady saves Empath from execution (game rule -> 0).
        g.day(|d| {
            d.execute(empath);
        }).unwrap();
        g.assert_alive(empath);
        assert_math(&mut g, 0);
    }

    #[test]
    fn many_abilities_failing_under_vortox_and_protections_gives_large_number() {
        // 14 players: Puzzlemaster(1), TeaLady(2), Gambler(3), Monk(4), Lycanthrope(5), Fool(6),
        // Clockmaker(7), Empath(8), Undertaker(9), Pixie(10), Poisoner(11), GenericMinion(12..13), Vortox(14).
        // Gossip is out of play for Pixie under Vortox. Clockmaker distance = 1; Empath count = 0.
        let (mut g, [pm, _tl, gambler, monk, lycan, fool, cm, empath, ut, pixie, poisoner, vortox]) =
            TestGame::new_with_out_of_play(
                [
                    Puzzlemaster,
                    TeaLady,
                    Gambler,
                    Monk,
                    Lycanthrope,
                    Fool,
                    Clockmaker,
                    Empath,
                    Undertaker,
                    Pixie,
                    Poisoner,
                    Vortox,
                ],
                &[Gossip],
                14,
            );
        let minion = g.player(GenericMinion);

        // Night 1: Vortox forces false info on Pixie (out-of-play Gossip), Empath (1 != 0),
        // and Clockmaker (2 != 1) -> 3 abnormal players!
        g.night(|n| {
            n.point(poisoner, pm);
            n.learn_character(pixie, Gossip);
            n.learn_number(empath, 1);
            n.learn_number(cm, 2);
        }).unwrap();
        assert_math(&mut g, 3);

        // Day 1: Poisoned Puzzlemaster guesses Vortox (wrong) yet learns Vortox (+1 on PM);
        // execute GenericMinion (so Vortox doesn't win and Undertaker wakes tonight).
        g.day(|d| {
            d.puzzle_guess(pm, vortox, vortox);
            d.execute(minion);
        }).unwrap();
        assert_math(&mut g, 1);

        // Night 2 (all 6 abnormal players in the SAME day+night!):
        // 1. Puzzlemaster (wrong guess outcome from Day 1)
        // 2. Gambler (wrong guess saved by Tea Lady)
        // 3. Lycanthrope (picked unspent Fool, blocked by Fool)
        // 4. Vortox (attacked Monk-protected cm, blocked by Monk)
        // 5. Undertaker (false role under Vortox)
        // 6. Empath (false number under Vortox)
        g.night(|n| {
            n.point(poisoner, pm);
            n.point(monk, cm);
            n.gamble(gambler, vortox, GenericTown);
            n.point(lycan, fool);
            n.point(vortox, cm);
            n.learn_character(ut, GenericTown);
            n.learn_number(empath, 1);
        }).unwrap();
        g.assert_alive(gambler);
        g.assert_alive(fool);
        g.assert_alive(cm);
        assert_math(&mut g, 6);
    }

    #[test]
    fn many_abilities_failing_from_multiple_droison_sources_simultaneously() {
        // 9 players (5 Townsfolk, 2 Outsiders, 1 Minion, 1 Demon); Pixie out of play so Drunk thinks Pixie.
        let (mut g, [_, drunk, _pm, cm, empath, gossip, fool, poisoner, lleech]) =
            TestGame::new_with_out_of_play(
                [
                    GenericTown,
                    Drunk,
                    Puzzlemaster,
                    Clockmaker,
                    Empath,
                    Gossip,
                    Fool,
                    Poisoner,
                    Lleech,
                ],
                &[Pixie],
                9,
            );

        // Night 1 (3 simultaneous failures from Lleech host + Puzzlemaster + Drunk jinx!):
        // - Lleech hosts Empath -> Empath (neighbors CM & Gossip = 0 evil) learns false 2 (+1)
        // - Puzzlemaster drunks Clockmaker (forced by impossible distance 0, true is 1) -> (+1)
        // - Drunk (must think Pixie) learns out-of-play Pixie -> Drunk jinx (+1)
        // - Poisoner poisons Fool (prepares Day 1 failure)
        g.night(|n| {
            n.point(lleech, empath);
            n.point(poisoner, fool);
            n.learn_character(drunk, Pixie);
            n.learn_number(empath, 2);
            n.learn_number(cm, 0);
        }).unwrap();
        assert_math(&mut g, 3);

        // Day 1: Poisoned Fool dies on 1st execution (+1); Gossip makes true statement.
        g.day(|d| {
            d.gossip(gossip, |_| true);
            d.execute(fool);
        }).unwrap();
        g.assert_dead(fool);

        // Night 2 (3 simultaneous failures in the same day+night!):
        // 1. Fool (died poisoned on Day 1)
        // 2. Gossip (poisoned by Poisoner tonight, true statement fails to kill)
        // 3. Empath (still Lleech's host, learns false 2)
        g.night(|n| {
            n.point(poisoner, gossip);
            n.point(lleech, cm);
            n.learn_number(empath, 2);
        }).unwrap();
        g.assert_dead(cm);
        assert_math(&mut g, 3);
    }

    // --- Focused edge-case groups ---

    #[test]
    fn droisoned_info_that_happens_to_be_true_gives_zero() {
        // 8 players (5 Townsfolk, 1 Outsider = Drunk thinking Fool, 1 Minion, 1 Demon).
        let (mut g, [_, drunk, cm, empath, ut, pixie, poisoner]) = TestGame::new_with_out_of_play(
            [GenericTown, Drunk, Clockmaker, Empath, Undertaker, Pixie, Poisoner],
            &[Fool],
            8,
        );
        let t1 = g.player(GenericTown);

        // Night 1: Poisoned Clockmaker learns TRUE distance 1 (Poisoner 7 to Demon 8) -> 0!
        g.night(|n| {
            n.point(poisoner, cm);
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 0);
            n.learn_number(cm, 1);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 1: execute t1. Night 2: Poisoned Undertaker learns TRUE GenericTown -> 0!
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.night(|n| {
            n.point(poisoner, ut);
            n.learn_character(ut, GenericTown);
            n.learn_number(empath, 0);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 2 -> Night 3: Poisoned Empath learns TRUE 0 -> 0!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, empath);
            n.learn_number(empath, 0);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 3 -> Drunk thinking they're Fool dying on 1st execution -> Drunk jinx MUST count (+1)!
        g.day(|d| {
            d.execute(drunk);
        }).unwrap();
        g.assert_dead(drunk);
        assert_math(&mut g, 1);
    }

    #[test]
    fn drunk_true_info_is_zero_and_false_info_is_one() {
        let (mut g, [_, drunk]) =
            TestGame::new_with_out_of_play([GenericTown, Drunk], &[Empath], 6);

        g.night(|n| {
            n.learn_number(drunk, 2); // False (true is 0) -> forced 1!
        }).unwrap();
        assert_math(&mut g, 1);

        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.learn_number(drunk, 0); // True -> forced 0!
        }).unwrap();
        assert_math(&mut g, 0);
    }

    #[test]
    fn ravenkeeper_killed_by_pukka_false_vs_true() {
        let (mut g, [rk, pukka]) = TestGame::new([Ravenkeeper, Pukka], 5);
        let minion = g.player(GenericMinion);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(pukka, rk);
        }).unwrap();
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(pukka, t1);
            n.point(rk, minion);
            n.learn_character(rk, GenericTown); // False -> 1.
        }).unwrap();
        assert_math(&mut g, 1);
    }

    #[test]
    fn ravenkeeper_killed_by_pukka_true_info_is_zero() {
        let (mut g, [rk, pukka]) = TestGame::new([Ravenkeeper, Pukka], 5);
        let minion = g.player(GenericMinion);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(pukka, rk);
        }).unwrap();
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(pukka, t1);
            n.point(rk, minion);
            n.learn_character(rk, GenericMinion); // True -> 0.
        }).unwrap();
        assert_math(&mut g, 0);
    }

    #[test]
    fn pixie_and_cannibal_ability_grants() {
        // 10 players: 1=Pixie, 2=Cannibal, 3=Clockmaker, 4=Empath, 5=Poisoner(E), 6..8=Town, 9=Minion(E), 10=Demon(E).
        // Clockmaker distance: Minion(9) to Demon(10) = 1. Empath(4) neighbors CM(3) & Poisoner(5) -> 1.
        let (mut g, [pixie, cannibal, cm, empath, poisoner]) =
            TestGame::new([Pixie, Cannibal, Clockmaker, Empath, Poisoner], 10);
        let minion = g.player(GenericMinion);

        // Night 1: Sober Pixie learns Empath (locks target = empath).
        g.night(|n| {
            n.point(poisoner, minion);
            n.learn_character(pixie, Empath);
            n.learn_number(cm, 1);
            n.learn_number(empath, 1);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 1: Execute evil Minion -> Cannibal self-poisoned.
        // Night 2: Poisoner ALSO targets Cannibal; fake Empath 3 is STILL 0!
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g.night(|n| {
            n.point(poisoner, cannibal);
            n.learn_number(cannibal, 3);
            n.learn_number(empath, 1);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 2: Execute Clockmaker -> cures Cannibal & grants real Clockmaker.
        // Night 3: Poisoner poisons Cannibal -> false Clockmaker 2 (+1 on Cannibal)!
        g.day(|d| {
            d.execute(cm);
        }).unwrap();
        g.night(|n| {
            n.point(poisoner, cannibal);
            n.learn_number(cannibal, 2);
            n.learn_number(empath, 1);
        }).unwrap();
        assert_math(&mut g, 1);

        // Day 3 -> Night 4: Poisoner poisons Pixie; Day 4: Empath executed while Pixie mad ->
        // Pixie fails to gain ability (+1 on Pixie)!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, pixie);
            n.learn_number(empath, 1);
        }).unwrap();
        g.day(|d| {
            d.mad(pixie, Empath);
            d.execute(empath);
        }).unwrap();
        assert_math(&mut g, 1);
    }

    #[test]
    fn poisoned_monk_tea_lady_gambler_lycanthrope_gossip_damsel_and_barber() {
        // 9 players (2 Outsiders: Damsel + Barber, 5 TF, 1 Minion = Poisoner, 1 Demon):
        // Seats: 1=GenericTown, 2=TeaLady, 3=Gambler, 4=Monk, 5=Lycanthrope, 6=Damsel(O),
        // 7=Barber(O), 8=Poisoner(E), 9=GenericDemon(E).
        let (mut g, [t1, tl, gambler, monk, lycan, damsel, barber, poisoner]) = TestGame::new(
            [
                GenericTown,
                TeaLady,
                Gambler,
                Monk,
                Lycanthrope,
                Damsel,
                Barber,
                Poisoner,
            ],
            9,
        );
        let demon = g.player(GenericDemon);

        // Night 1 -> Day 1: Poisoned Damsel survives Minion guess (+1).
        g.night(|n| {
            n.learn_character(poisoner, Damsel);
            n.point(poisoner, damsel);
        }).unwrap();
        g.day(|d| {
            d.damsel_guess(poisoner, damsel);
        }).unwrap();
        assert_math(&mut g, 1);

        // Night 2: Poisoned Monk picks damsel, Demon kills damsel (+1 on Monk -> total 2 with Damsel from Day 1).
        g.night(|n| {
            n.point(poisoner, monk);
            n.point(monk, damsel);
            n.gamble(gambler, demon, GenericDemon);
            n.point(lycan, poisoner);
            n.point(demon, damsel);
        }).unwrap();
        g.assert_dead(damsel);
        assert_math(&mut g, 2);

        // Day 2 -> Night 3: Poisoned Monk picks barber, Demon does NOT attack barber (0);
        // Poisoned Gambler / Lycanthrope tested on subsequent nights.
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, monk);
            n.point(monk, barber);
            n.gamble(gambler, demon, GenericDemon);
            n.point(lycan, poisoner);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 3 -> Night 4: Poisoned Lycanthrope picks Evil (0) then Good (next night +1).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, lycan);
            n.point(monk, barber);
            n.gamble(gambler, demon, GenericDemon);
            n.point(lycan, poisoner);
        }).unwrap();
        assert_math(&mut g, 0);

        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, lycan);
            n.point(monk, barber);
            n.gamble(gambler, demon, GenericDemon);
            n.point(lycan, barber);
        }).unwrap();
        assert_math(&mut g, 1);

        // Day 5 -> Night 6: Poisoned Gambler survives wrong guess (+1).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, gambler);
            n.point(monk, barber);
            n.gamble(gambler, demon, GenericTown);
            n.point(lycan, poisoner);
        }).unwrap();
        g.assert_alive(gambler);
        assert_math(&mut g, 1);

        // Day 6 -> Night 7 -> Day 7: Poisoned Tea Lady fails to save t1 from execution (+1).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, tl);
            n.point(monk, barber);
            n.gamble(gambler, demon, GenericDemon);
            n.point(lycan, poisoner);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
        assert_math(&mut g, 1);

        // Night 8 -> Day 8: Poisoned Barber dies by execution without triggering swap (+1).
        g.night(|n| {
            n.point(poisoner, barber);
            n.point(monk, tl);
            n.gamble(gambler, demon, GenericDemon);
            n.point(lycan, poisoner);
        }).unwrap();
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        g.assert_dead(barber);
        assert_math(&mut g, 1);
    }

    #[test]
    fn lycanthrope_blocking_gossip_and_pukka_poisoning_lycanthrope() {
        let (mut g, [lycan, gossip, pukka]) = TestGame::new([Lycanthrope, Gossip, Pukka], 6);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        // Day 1: Gossip true. Night 2: Lycanthrope kills t2, blocking BOTH Pukka's kill on t1
        // (+1 on Pukka) and Gossip (+1 on Gossip) -> 2!
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        g.night(|n| {
            n.point(lycan, t2);
            n.point(pukka, gossip);
        }).unwrap();
        g.assert_dead(t2);
        g.assert_alive(t1);
        assert_math(&mut g, 2);

        // Day 2 -> Night 3: Lycanthrope kills t1, then Pukka poisons Lycanthrope -> breaks
        // Lycanthrope's kill-block so gossip dies too (+1 on Lycanthrope)!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(lycan, t1);
            n.point(pukka, lycan);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_dead(gossip);
        assert_math(&mut g, 1);
    }

    #[test]
    fn minions_and_pukka_poisoned_and_blocked() {
        // 10 players: 1=Monk, 2=Poisoner(E), 3=DevilsAdvocate(E), 4=Pukka(E), 5..10=GenericTown.
        let (mut g, [monk, poisoner, da, pukka]) =
            TestGame::new([Monk, Poisoner, DevilsAdvocate, Pukka], 10);
        let [t1, t2, t3] = g.players(GenericTown);

        // Night 1: Poisoner on t1; Pukka poisons DA before DA picks t2 -> 0.
        g.night(|n| {
            n.point(poisoner, t1);
            n.point(pukka, da);
            n.point(da, t2);
        }).unwrap();
        assert_math(&mut g, 0);

        // Day 1: t2 dies because DA was poisoned (+1 on DA).
        g.day(|d| {
            d.execute(t2);
        }).unwrap();
        g.assert_dead(t2);
        assert_math(&mut g, 1);

        // Night 2: Monk protects t3; Pukka poisons t3 (blocked by Monk -> +1 on Pukka!) and kills DA;
        // total = 2 (DA from Day 1 + Pukka tonight)!
        g.night(|n| {
            n.point(poisoner, t1);
            n.point(monk, t3);
            n.point(da, t1);
            n.point(pukka, t3);
        }).unwrap();
        g.assert_dead(da);
        assert_math(&mut g, 2);

        // Day 2 -> Night 3: Poisoner poisons Pukka -> Pukka fails to act (+1 on Pukka).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, pukka);
            n.point(monk, t3);
            n.point(pukka, t1);
        }).unwrap();
        assert_math(&mut g, 1);

        // Day 3 -> Night 4: Pukka poisons Poisoner; Day 4 -> Night 5: Pukka-poisoned Poisoner fails (+1)!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, t1);
            n.point(monk, t3);
            n.point(pukka, poisoner);
        }).unwrap();
        assert_math(&mut g, 0);

        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, t1);
            n.point(monk, t3);
            n.point(pukka, t1);
        }).unwrap();
        assert_math(&mut g, 1);
    }

    #[test]
    fn lleech_poisoned_kill_and_immortality_failure() {
        let (mut g, [poisoner, lleech]) = TestGame::new([Poisoner, Lleech], 5);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(lleech, t1);
            n.point(poisoner, t1);
        }).unwrap();
        assert_math(&mut g, 0);

        // Night 2: Poisoner poisons Lleech -> Lleech fails to kill t1 (+1 on Lleech).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, lleech);
            n.point(lleech, t1);
        }).unwrap();
        assert_math(&mut g, 1);

        // Day 2: Lleech is still poisoned when executed -> loses immortality (+1 on Lleech)!
        g.day(|d| {
            d.execute(lleech);
        }).unwrap();
        g.assert_dead(lleech);
        assert_math(&mut g, 1);
    }

    #[test]
    fn mastermind_poisoned_failing_to_extend_game() {
        let (mut g, [mm, poisoner]) = TestGame::new([Mastermind, Poisoner], 10);
        let demon = g.player(GenericDemon);

        g.night(|n| {
            n.point(poisoner, mm);
        }).unwrap();
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        assert_math(&mut g, 1);
    }

    #[test]
    fn vortox_true_info_from_monk_or_poisoner_counts_vortox() {
        // Seats: 1=Monk, 2=Empath, 3=Poisoner(E), 4=Vortox(E), 5..6=GenericTown.
        // Empath's true neighbor count is 1 (Monk Good + Poisoner Evil).
        let (mut g, [monk, empath, poisoner, vortox]) =
            TestGame::new([Monk, Empath, Poisoner, Vortox], 6);
        let [t1, t2] = g.players(GenericTown);

        // Night 1: Vortox forces false 0 on Empath (+1 on Empath).
        g.night(|n| {
            n.point(poisoner, t1);
            n.learn_number(empath, 0);
        }).unwrap();
        assert_math(&mut g, 1);

        // Day 1: execute t1. Night 2: Monk protects Empath -> Empath learns true 1 ->
        // Vortox's info inversion was blocked (+1 on Vortox).
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.night(|n| {
            n.point(poisoner, t2);
            n.point(monk, empath);
            n.point(vortox, t2);
            n.learn_number(empath, 1);
        }).unwrap();
        assert_math(&mut g, 1);

        // Day 2: execute monk (Empath now neighbors Poisoner(3) and Vortox(4) -> true is 2!).
        // Night 3: Poisoner poisons Vortox -> Empath learns true 2 -> Vortox abnormal (+1)!
        g.day(|d| {
            d.execute(monk);
        }).unwrap();
        g.night(|n| {
            n.point(poisoner, vortox);
            n.point(vortox, empath);
            n.learn_number(empath, 2);
        }).unwrap();
        assert_math(&mut g, 1);
    }
}
