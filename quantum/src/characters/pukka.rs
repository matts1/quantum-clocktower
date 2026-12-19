use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::{Bool, Sym};

/// Pukka: Each night, choose a player: they are poisoned.
/// The previously poisoned player dies then becomes healthy.
pub struct Pukka;

impl CharacterBehavior for Pukka {
    const TYPE: CharacterType = CharacterType::Demon;

    fn night(game: &mut Game, p: PlayerId) {
        game.use_ability(p, Ability::Pukka, |g, succeeded| {
            g.expect_point(p, |g, target| {
                let prev = g.player(p).player_token(Ability::Pukka, Reminder::Poisoned);
                g.when(succeeded.clone(), |g| {
                    // Step 1: Poison `target` immediately (unless Monk-protected), keeping `prev`
                    // poisoned via `Dying` while their death resolves so poisoning Monk/TeaLady
                    // breaks their protection before `prev` dies.
                    g.place_player_token(p, Ability::Pukka, Reminder::Dying, &prev);
                    g.remove_token(p, Ability::Pukka, Reminder::Poisoned);
                    let target_safe = g.monk_protected(target);
                    g.when(target_safe.clone(), |g| g.mark_abnormal(p));
                    g.when(!target_safe, |g| {
                        g.place_player_token(
                            p,
                            Ability::Pukka,
                            Reminder::Poisoned,
                            &Sym::constant(target),
                        );
                        g.monk_abnormal(target);
                    });

                    // Step 2: Previously poisoned player dies (while still poisoned), then becomes healthy.
                    let still_works = g.works(p, Ability::Pukka);
                    for victim in prev.values() {
                        g.when(prev.is(victim), |g| {
                            g.kill(Some(p), victim, KillSource::Demon, still_works.clone());
                        });
                    }
                    g.remove_token(p, Ability::Pukka, Reminder::Dying);
                });

                // Abnormal if Pukka failed to act due to droisoning.
                g.when(!&succeeded, |g| g.mark_abnormal(p));
            });
        });
    }
}

impl Game {
    /// True if `p` is currently poisoned by a working Pukka (blocked by Monk protection),
    /// given `droisoned` and `monk_prot`.
    pub fn pukka_poisons(&self, p: PlayerId, droisoned: &[Bool], monk_prot: &[Bool]) -> Bool {
        let raw = self.any_player(|q| {
            let ql = self.player(q);
            let target = ql.player_token(Ability::Pukka, Reminder::Poisoned).is(p)
                | ql.player_token(Ability::Pukka, Reminder::Dying).is(p);
            let active = if q == p {
                ql.is_alive() & ql.has_ability(Ability::Pukka)
            } else {
                self.works_with(q, Ability::Pukka, droisoned)
            };
            active & target
        });
        raw & !&monk_prot[p.index()]
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn pukka_poisons_then_kills_while_still_poisoned() {
        let (mut g, [pukka, _, fool, empath]) =
            TestGame::new([Pukka, GenericMinion, Fool, Empath], 5);

        // Night 1: Pukka poisons Fool; Fool is still alive on Night 1.
        g.night(|n| {
            n.point(pukka, fool);
            n.learn_number(empath, 0);
        }).unwrap();
        g.assert_alive(fool);

        // Night 2: Pukka picks Empath -> Fool dies while still poisoned (so Fool cannot save!),
        // and Empath is now poisoned so he can receive false 2 (true is 1).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(pukka, empath);
            n.learn_number(empath, 2);
        }).unwrap();
        g.assert_dead(fool);
        g.assert_alive(empath);
    }

    #[test]
    fn pukka_moves_poison_making_previous_target_healthy() {
        let (mut g, [pukka]) = TestGame::new([Pukka], 5);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        let t1_poisoned = g.droisoned(t1);
        let t2_poisoned = g.droisoned(t2);
        g.assert_true(&t1_poisoned);
        g.assert_false(&t2_poisoned);

        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(pukka, t2);
        }).unwrap();
        g.assert_dead(t1);
        let t1_poisoned_after = g.droisoned(t1);
        let t2_poisoned_after = g.droisoned(t2);
        g.assert_false(&t1_poisoned_after);
        g.assert_true(&t2_poisoned_after);
    }

    #[test]
    fn pukka_must_wake_night_1() {
        let (mut g, _) = TestGame::new([Pukka], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn pukka_poisoned_by_poisoner_pauses_poison_and_resumes_kill() {
        let (mut g, [pukka, poisoner]) = TestGame::new([Pukka, Poisoner], 5);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(poisoner, t2);
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Poisoner poisons Pukka -> t1's poison pauses, t1 stays alive, t2 is not poisoned!
        g.night(|n| {
            n.point(poisoner, pukka);
            n.point(pukka, t2);
        }).unwrap();
        g.assert_alive(t1);
        let t1_poisoned = g.droisoned(t1);
        let t2_poisoned = g.droisoned(t2);
        g.assert_false(&t1_poisoned);
        g.assert_false(&t2_poisoned);

        // Night 3: Poisoner moves off Pukka -> Pukka sobers up and kills t1!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, t2);
            n.point(pukka, t2);
        }).unwrap();
        g.assert_dead(t1);
    }

    #[test]
    fn pukka_poisoning_monk_breaks_monk_protection_on_previous_target() {
        let (mut g, [pukka, monk]) = TestGame::new([Pukka, Monk], 5);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Monk protects t1, but Pukka chooses Monk -> Monk is poisoned BEFORE t1's kill
        // resolves, so Monk's protection breaks and t1 dies!
        g.night(|n| {
            n.point(monk, t1);
            n.point(pukka, monk);
        }).unwrap();
        g.assert_dead(t1);
        let monk_poisoned = g.droisoned(monk);
        g.assert_true(&monk_poisoned);
    }

    #[test]
    fn pukka_poisoning_tea_lady_breaks_protection_on_previous_target() {
        let (mut g, [pukka, t1, tl, _]) =
            TestGame::new([Pukka, GenericTown, TeaLady, GenericTown], 5);

        // Night 1: Pukka poisons t1 (adjacent to Tea Lady with two Good neighbors).
        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Pukka chooses Tea Lady -> Tea Lady is poisoned BEFORE t1's kill resolves, so t1 dies!
        g.night(|n| {
            n.point(pukka, tl);
        }).unwrap();
        g.assert_dead(t1);
    }

    #[test]
    fn pukka_poisoning_monk_breaks_monk_protection_on_fool() {
        let (mut g, [pukka, monk, fool]) = TestGame::new([Pukka, Monk, Fool], 5);

        // Night 1: Pukka poisons Fool.
        g.night(|n| {
            n.point(pukka, fool);
        }).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Monk protects Fool, then Pukka chooses Monk -> Monk is poisoned before Fool's
        // kill resolves, so Fool stays poisoned by Pukka and dies despite unspent Fool save!
        g.night(|n| {
            n.point(monk, fool);
            n.point(pukka, monk);
        }).unwrap();
        g.assert_dead(fool);
        let monk_poisoned = g.droisoned(monk);
        g.assert_true(&monk_poisoned);
    }

    #[test]
    fn pukka_targeting_self_poisons_self_and_does_not_kill_self() {
        let (mut g, [pukka]) = TestGame::new([Pukka], 5);
        let t1 = g.player(GenericTown);

        // Night 1: Pukka chooses self -> Pukka is now self-poisoned.
        g.night(|n| {
            n.point(pukka, pukka);
        }).unwrap();
        let pukka_poisoned = g.droisoned(pukka);
        g.assert_true(&pukka_poisoned);

        g.day(|_| {}).unwrap();
        // Night 2: poisoned Pukka chooses t1 -> fails to kill self AND fails to poison t1.
        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.assert_alive(pukka);
        let t1_poisoned = g.droisoned(t1);
        g.assert_false(&t1_poisoned);
    }

    #[test]
    fn pukka_targeting_self_on_night_2_spares_previous_target() {
        let (mut g, [pukka]) = TestGame::new([Pukka], 5);
        let t1 = g.player(GenericTown);

        // Night 1: Pukka poisons t1.
        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Pukka chooses self -> self-poisons before t1's kill resolves, sparing t1!
        g.night(|n| {
            n.point(pukka, pukka);
        }).unwrap();
        g.assert_alive(t1);
        let t1_poisoned = g.droisoned(t1);
        let pukka_poisoned = g.droisoned(pukka);
        g.assert_false(&t1_poisoned);
        g.assert_true(&pukka_poisoned);
    }
}
