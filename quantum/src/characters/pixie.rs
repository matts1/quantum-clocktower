use crate::characters::{Ability, Character, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;

/// Pixie: You start knowing 1 in-play Townsfolk. If you were mad that you were this character,
/// you gain their ability when they die.
pub struct Pixie;

impl CharacterBehavior for Pixie {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        let not_shown = !game.player(p).has_token(Ability::Pixie, Reminder::PixieRole);
        game.when(not_shown, |g| {
            g.use_ability(p, Ability::Pixie, |g, succeeded| {
                let others: Vec<PlayerId> = g.player_ids().filter(|&q| q != p).collect();
                let attached_player = g.fresh_choice(&others);
                let target_char = attached_player.flat_map(|q| g.player(q).character.clone());

                let learned = g.expect_character(p, Ability::Pixie, &succeeded, |_| {
                    target_char.clone()
                });
                // Even when droisoned or Vortoxed, Pixie must be shown a Townsfolk.
                g.require(learned.matches(|ch| ch.character_type() == CharacterType::Townsfolk));

                g.place_character_token(p, Ability::Pixie, Reminder::PixieRole, &learned);
                g.place_player_token(p, Ability::Pixie, Reminder::PixieTarget, &attached_player);

                // Under Vortox, `learned` must be out of play.
                g.when(g.info_vortoxed(p, Ability::Pixie) & g.player(p).has_ability(Ability::Pixie), |g| {
                    g.forbid(learned.satisfies(|ch| g.is_in_play(ch)));
                });
            });
        });
    }

    fn day(game: &mut Game, day: &Day) {
        game.clear_token(Ability::Pixie, Reminder::Mad);
        for &(player, role) in day.madness() {
            let matches_role = game
                .player(player)
                .character_token(Ability::Pixie, Reminder::PixieRole)
                .is(role);
            game.when(matches_role, |g| {
                g.place_token(player, Ability::Pixie, Reminder::Mad);
            });
        }
    }

    fn on_player_died(game: &mut Game, victim: PlayerId, _source: KillSource) {
        for p in game.player_ids() {
            let pl = game.player(p);
            let linked = pl
                .player_token(Ability::Pixie, Reminder::PixieTarget)
                .is(victim);
            let mad = pl.has_token(Ability::Pixie, Reminder::Mad);
            game.when(linked & mad, |g| {
                g.use_ability(p, Ability::Pixie, |g, succeeded| {
                    let role_sym = g
                        .player(p)
                        .character_token(Ability::Pixie, Reminder::PixieRole);
                    let gained = role_sym
                        .only_when(&!role_sym.is(Character::Pixie))
                        .map(Character::ability);
                    g.when(succeeded.clone(), |g| {
                        g.grant_ability(p, Ability::Pixie, &gained);
                    });
                    g.when(!succeeded, |g| g.mark_abnormal(p));
                });
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn pixie_learns_in_play_townsfolk_and_gains_ability_when_mad() {
        let (mut g, [pixie, empath]) = TestGame::new([Pixie, Empath], 5);

        // Night 1: Pixie learns Empath (in-play Townsfolk), Empath learns 1 (Demon neighbor).
        g.night(|n| {
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 0);
        }).unwrap();
        // Day 1: Pixie is mad as Empath; Empath is executed and dies -> Pixie gains Empath!
        g.day(|d| {
            d.mad(pixie, Empath);
            d.execute(empath);
        }).unwrap();
        g.assert_dead(empath);

        // Night 2: Pixie now wakes as Empath! Neighbors of seat 1 (pixie) are seat 3 (GenericTown)
        // and seat 5 (GenericDemon) since seat 2 (empath) is dead -> 1 evil neighbor.
        g.night(|n| {
            n.learn_number(pixie, 1);
        }).unwrap();
    }

    #[test]
    fn pixie_must_wake_night_1() {
        let (mut g, [_pixie]) = TestGame::new([Pixie], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn pixie_rejects_non_townsfolk() {
        let (mut g, [pixie, cm]) = TestGame::new([Pixie, Clockmaker], 5);
        assert!(g.night(|n| {
            n.learn_character(pixie, GenericMinion);
            n.learn_number(cm, 1);
        }).is_err());
    }

    #[test]
    fn pixie_sober_rejects_out_of_play_townsfolk() {
        let (mut g, [pixie]) = TestGame::new_with_out_of_play([Pixie], &[Empath], 5);

        // Empath is NOT in play -> sober Pixie cannot learn Empath.
        assert!(g.night(|n| {
            n.learn_character(pixie, Empath);
        }).is_err());
    }

    #[test]
    fn pixie_does_not_gain_ability_if_not_mad() {
        let (mut g, [pixie, empath]) = TestGame::new([Pixie, Empath], 5);

        g.night(|n| {
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 0);
        }).unwrap();
        // Pixie is NOT mad as Empath when Empath dies.
        g.day(|d| {
            d.execute(empath);
        }).unwrap();
        // Pixie should NOT wake as Empath on Night 2.
        assert!(g.night(|n| {
            n.learn_number(pixie, 1);
        }).is_err());
    }

    #[test]
    fn pixie_poisoned_when_linked_player_dies_does_not_gain_ability() {
        let (mut g, [pixie, empath, poisoner]) = TestGame::new([Pixie, Empath, Poisoner], 5);
        let t1 = g.player(GenericTown);

        // Night 1: Poisoner poisons Pixie (so Pixie is poisoned during Day 1!).
        // Empath (seat 2) sits between Pixie (Good) and Poisoner (Evil) -> true count is 1.
        g.night(|n| {
            n.point(poisoner, pixie);
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 1);
        }).unwrap();
        // Day 1: Empath dies while Pixie is mad, but Pixie is poisoned -> cannot gain ability!
        g.day(|d| {
            d.mad(pixie, Empath);
            d.execute(empath);
        }).unwrap();
        // Night 2: Poisoner moves to t1 -> Pixie still did NOT gain Empath!
        assert!(g.night(|n| {
            n.point(poisoner, t1);
            n.learn_number(pixie, 1);
        }).is_err());
    }

    #[test]
    fn pixie_under_vortox_learns_out_of_play_townsfolk_and_gains_it_when_linked_dies() {
        let (mut g, [pixie, vortox]) =
            TestGame::new_with_out_of_play([Pixie, Vortox], &[Clockmaker], 5);
        let [t1, t2] = g.players(GenericTown);

        // Under Vortox, Pixie learns OUT-OF-PLAY Townsfolk (Clockmaker), linked to t1 or t2.
        g.night(|n| {
            n.learn_character(pixie, Clockmaker);
        }).unwrap();
        // Day 1: Pixie is mad as Clockmaker; t1 is executed and dies (locks link to t1!).
        g.day(|d| {
            d.mad(pixie, Clockmaker);
            d.execute(t1);
        }).unwrap();
        // Night 2: Pixie gained Clockmaker! Under Vortox, true Clockmaker distance is 2 (Vortox
        // seat 2, Minion seat 5), so Pixie-Clockmaker must learn a FALSE number (e.g. 1).
        g.night(|n| {
            n.point(vortox, t2);
            n.learn_number(pixie, 1);
        }).unwrap();
    }

    #[test]
    fn pixie_under_vortox_rejects_in_play_townsfolk() {
        let (mut g, [pixie, empath, _vortox]) = TestGame::new([Pixie, Empath, Vortox], 5);

        // Empath IS in play -> under Vortox, Pixie cannot learn Empath!
        assert!(g.night(|n| {
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 2);
        }).is_err());
    }

    #[test]
    fn pixie_still_gains_original_role_after_linked_player_barber_swaps() {
        let (mut g, [pixie, empath, barber]) = TestGame::new([Pixie, Empath, Barber], 6);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        // Night 1: Pixie learns Empath (linked to seat 2 `empath`).
        g.night(|n| {
            n.learn_character(pixie, Empath);
            n.learn_number(empath, 0);
        }).unwrap();
        // Day 1: execute Barber -> triggers swap on Night 2.
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        // Night 2: Demon swaps `empath` (seat 2) with `t1` (seat 4)! Now `t1` wakes as Empath!
        g.night(|n| {
            n.barber_swap(demon, empath, t1);
            n.learn_number(t1, 1);
        }).unwrap();
        // Day 2: Pixie is mad as Empath; seat 2 (original linked player, now GenericTown) dies!
        g.day(|d| {
            d.mad(pixie, Empath);
            d.execute(empath);
        }).unwrap();
        // Night 3: Pixie STILL gained Empath even though seat 2 was now GenericTown!
        g.night(|n| {
            n.learn_number(pixie, 1);
            n.learn_number(t1, 1);
        }).unwrap();
    }
}
