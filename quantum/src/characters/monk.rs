use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::{Bool, Sym};

/// Monk: Each night*, choose a player (not yourself): they are safe from the Demon tonight.
pub struct Monk;

impl CharacterBehavior for Monk {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        if game.is_first_night() {
            return;
        }
        game.use_ability(p, Ability::Monk, |g, succeeded| {
            g.expect_point(p, |g, target| {
                g.require(Bool::from(p != target));
                g.place_player_token(
                    p,
                    Ability::Monk,
                    Reminder::LastTarget,
                    &Sym::constant(target),
                );
                g.when(succeeded.clone(), |g| {
                    g.place_player_token(
                        p,
                        Ability::Monk,
                        Reminder::Protected,
                        &Sym::constant(target),
                    );
                });
            });
        });
    }

    fn day(game: &mut Game, _day: &Day) {
        // Monk's SAFE token expires at dawn ("safe from the Demon tonight").
        game.clear_token(Ability::Monk, Reminder::Protected);
        game.clear_token(Ability::Monk, Reminder::LastTarget);
    }

    fn on_try_kill(game: &mut Game, target: PlayerId, source: KillSource) -> Bool {
        if source != KillSource::Demon {
            return Bool::FALSE;
        }
        let saved = game.monk_protected(target);
        game.when(!&saved, |g| g.monk_abnormal(target));
        saved
    }
}

impl Game {
    /// True if `target` is safe from the Demon due to a working Monk tonight, given `droisoned`.
    pub fn monk_protected_with(&self, target: PlayerId, droisoned: &[Bool]) -> Bool {
        self.any_player(|m| {
            self.works_with(m, Ability::Monk, droisoned)
                & self
                    .player(m)
                    .player_token(Ability::Monk, Reminder::Protected)
                    .is(target)
        })
    }

    /// True if `target` is currently safe from the Demon due to a working Monk tonight.
    pub fn monk_protected(&self, target: PlayerId) -> Bool {
        let d = self.droisoned_all();
        self.monk_protected_with(target, &d)
    }

    /// Call when a player is affected by a demon.
    /// Marks any monk attempting to protect said player as abnormal.
    pub fn monk_abnormal(&mut self, target: PlayerId) {
        for m in self.player_ids() {
            let chosen = self
                .player(m)
                .player_token(Ability::Monk, Reminder::LastTarget)
                .is(target);
            self.when(chosen, |g| {
                g.use_ability(m, Ability::Monk, |g, succeeded| {
                    let protected = g
                        .player(m)
                        .player_token(Ability::Monk, Reminder::Protected)
                        .is(target);
                    g.when(!(succeeded & protected), |g| g.mark_abnormal(m));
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
    fn monk_protects_only_chosen_target_from_demon_for_one_night() {
        let (mut g, [monk]) = TestGame::new([Monk], 5);
        let demon = g.player(GenericDemon);
        let [t1, t2] = g.players(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Monk protects t1; Demon attacks t1 -> t1 survives!
        g.night(|n| {
            n.point(monk, t1);
            n.point(demon, t1);
        }).unwrap();
        g.assert_alive(t1);

        // Night 3: Monk switches to t2 -> t1 is no longer protected and dies!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(monk, t2);
            n.point(demon, t1);
        }).unwrap();
        g.assert_dead(t1);
    }

    #[test]
    fn monk_does_not_protect_from_execution() {
        let (mut g, [monk]) = TestGame::new([Monk], 5);
        let (demon, t1) = (g.player(GenericDemon), g.player(GenericTown));

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(monk, t1);
            n.point(demon, t1);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
    }

    #[test]
    fn monk_does_not_wake_night_1() {
        let (mut g, [monk]) = TestGame::new([Monk], 5);
        let t1 = g.player(GenericTown);
        assert!(g.night(|n| {
            n.point(monk, t1);
        }).is_err());
    }

    #[test]
    fn monk_must_wake_night_2() {
        let (mut g, _) = TestGame::new([Monk], 5);
        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn monk_cannot_protect_self() {
        let (mut g, [monk]) = TestGame::new([Monk], 5);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        assert!(g.night(|n| {
            n.point(monk, monk);
        }).is_err());
    }

    #[test]
    fn poisoned_monk_fails_to_protect() {
        let (mut g, [monk, poisoner]) = TestGame::new([Monk, Poisoner], 5);
        let (demon, t1) = (g.player(GenericDemon), g.player(GenericTown));

        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, monk);
            n.point(monk, t1);
            n.point(demon, t1);
        }).unwrap();
        g.assert_dead(t1);
    }

    fn monk_vortox_empath_before_night_2() -> TestGame {
        // Seats: 1=Monk, 2=Vortox (Evil), 3=Empath, 4=GenericTown (Good), 5=GenericMinion (Evil).
        // Empath's true neighbor count is 1 (Vortox + GenericTown).
        let (mut g, [_, _, empath]) = TestGame::new([Monk, Vortox, Empath], 5);
        let minion = g.player(GenericMinion);
        g.night(|n| {
            n.learn_number(empath, 0); // False under Vortox on Night 1 (unprotected).
        }).unwrap();
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g
    }

    #[test]
    fn monk_protects_townsfolk_from_vortox_false_info() {
        let mut g = monk_vortox_empath_before_night_2();
        let (monk, vortox, empath) = (g.player(Monk), g.player(Vortox), g.player(Empath));

        // Night 2: Monk protects Empath -> Empath survives Vortox attack AND learns true 1!
        g.night(|n| {
            n.point(monk, empath);
            n.point(vortox, empath);
            n.learn_number(empath, 1);
        }).unwrap();
        g.assert_alive(empath);
    }

    #[test]
    fn monk_protected_townsfolk_under_vortox_rejects_false_info() {
        let mut g = monk_vortox_empath_before_night_2();
        let (monk, vortox, empath) = (g.player(Monk), g.player(Vortox), g.player(Empath));

        assert!(g.night(|n| {
            n.point(monk, empath);
            n.point(vortox, empath);
            n.learn_number(empath, 0);
        }).is_err());
    }

    #[test]
    fn monk_blocks_pukka_new_poison() {
        let (mut g, [monk, pukka]) = TestGame::new([Monk, Pukka], 5);
        let minion = g.player(GenericMinion);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Monk protects t2 while Pukka chooses t2 -> t1 dies, t2 is NOT poisoned!
        g.night(|n| {
            n.point(monk, t2);
            n.point(pukka, t2);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_alive(t2);
        let t2_poisoned = g.droisoned(t2);
        g.assert_false(&t2_poisoned);

        // Night 3: Monk moves away -> t2 still does NOT die because Night 2 poison was blocked!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(monk, minion);
            n.point(pukka, minion);
        }).unwrap();
        g.assert_alive(t2);
    }

    #[test]
    fn monk_saves_and_cures_previously_pukka_poisoned_player() {
        let (mut g, [monk, pukka]) = TestGame::new([Monk, Pukka], 5);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Monk protects t1 while Pukka moves to t2 -> t1 survives AND becomes healthy!
        g.night(|n| {
            n.point(monk, t1);
            n.point(pukka, t2);
        }).unwrap();
        g.assert_alive(t1);
        let t1_poisoned = g.droisoned(t1);
        g.assert_false(&t1_poisoned);

        // After dawn removes Monk's SAFE token, t1 remains healthy.
        g.day(|_| {}).unwrap();
        let t1_poisoned_day = g.droisoned(t1);
        g.assert_false(&t1_poisoned_day);
    }
}
