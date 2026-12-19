use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::{Bool, Sym};

/// Lleech: Each night*, choose a player: they die. You start by choosing a player:
/// they are poisoned - you die if & only if they die.
pub struct Lleech;

impl CharacterBehavior for Lleech {
    const TYPE: CharacterType = CharacterType::Demon;

    fn on_ability_init(game: &mut Game, p: PlayerId) {
        game.use_ability(p, Ability::Lleech, |g, succeeded| {
            // The Lleech active token is used to show whether they picked the host tonight.
            g.place_token(p, Ability::Lleech, Reminder::Active);
            g.expect_point(p, |g, target| {
                g.when(succeeded.clone(), |g| {
                    g.place_player_token(
                        p,
                        Ability::Lleech,
                        Reminder::Poisoned,
                        &Sym::constant(target),
                    );
                    let target_safe = g.monk_protected(target);
                    g.when(target_safe.clone(), |g| g.mark_abnormal(p));
                    g.when(!target_safe, |g| g.monk_abnormal(target));
                    // Picking an already dead player instakills the Lleech.
                    g.when(!g.player(target).is_alive(), |g| {
                        g.kill(None, p, KillSource::LleechHost, Bool::TRUE);
                    });
                });
                g.when(!&succeeded, |g| g.mark_abnormal(p));
            });
        });
    }

    fn day(game: &mut Game, _day: &Day) {
        game.clear_token(Ability::Lleech, Reminder::Active);
    }

    fn night(game: &mut Game, p: PlayerId) {
        game.use_ability(p, Ability::Lleech, |g, succeeded| {
            // If a sober Lleech's host died earlier while Lleech was poisoned, Lleech dies now.
            let host_dead = g
                .player(p)
                .player_token(Ability::Lleech, Reminder::Poisoned)
                .satisfies(|h| !g.player(h).is_alive());
            g.when(&succeeded & &host_dead, |g| {
                g.kill(None, p, KillSource::LleechHost, Bool::TRUE);
            });

            // Attack if still alive and didn't already pick a host tonight.
            let picked_host_tonight = g.player(p).has_token(Ability::Lleech, Reminder::Active);
            g.when(g.player(p).is_alive() & !picked_host_tonight, |g| {
                g.expect_point(p, |g, target| {
                    g.kill(Some(p), target, KillSource::Demon, succeeded.clone());
                });
            });
        });
    }

    // The Lleech is invincible
    fn on_try_kill(game: &mut Game, target: PlayerId, source: KillSource) -> Bool {
        if source == KillSource::LleechHost {
            return Bool::FALSE;
        }
        game.use_ability(target, Ability::Lleech, |g, succeeded| {
            let host_alive = g
                .player(target)
                .player_token(Ability::Lleech, Reminder::Poisoned)
                .satisfies(|h| g.player(h).is_alive());
            g.when(!&succeeded & &host_alive, |g| g.mark_abnormal(target));
            succeeded & host_alive
        })
    }

    fn on_player_died(game: &mut Game, victim: PlayerId, source: KillSource) {
        if source == KillSource::LleechHost {
            return;
        }
        for lleech in game.player_ids() {
            let host = game
                .player(lleech)
                .player_token(Ability::Lleech, Reminder::Poisoned);
            if lleech == victim || host.is_empty() {
                continue;
            }
            game.use_ability(lleech, Ability::Lleech, |g, succeeded| {
                let is_host = host.is(victim);
                let host_dead = host.satisfies(|h| !g.player(h).is_alive());
                g.when(!&succeeded & &is_host, |g| g.mark_abnormal(lleech));

                // Lleech/Mastermind jinx: if host dies by execution with a working Mastermind,
                // Lleech survives for the extra day with no ability instead of dying.
                let mm_jinx = if source == KillSource::Execution {
                    &is_host
                        & g.when(&succeeded & &is_host, |g| {
                            let mm = g.activate_mastermind();
                            g.when(mm.clone(), |g| {
                                g.place_token(lleech, Ability::Lleech, Reminder::Used);
                                g.remove_token(lleech, Ability::Lleech, Reminder::Poisoned);
                            });
                            mm
                        })
                } else {
                    Bool::FALSE
                };
                g.when(succeeded & host_dead & !mm_jinx, |g| {
                    g.kill(None, lleech, KillSource::LleechHost, Bool::TRUE);
                });
            });
        }
    }
}

impl Game {
    /// True if `p` is currently poisoned as a working Lleech's host (blocked by Monk tonight),
    /// given `droisoned` and `monk_prot`.
    pub fn lleech_poisons(&self, p: PlayerId, droisoned: &[Bool], monk_prot: &[Bool]) -> Bool {
        let raw = self.any_player(|q| {
            let ql = self.player(q);
            let host = ql.player_token(Ability::Lleech, Reminder::Poisoned).is(p);
            let active = if q == p {
                ql.is_alive() & ql.has_ability(Ability::Lleech)
            } else {
                self.works_with(q, Ability::Lleech, droisoned)
            };
            active & host
        });
        raw & !&monk_prot[p.index()]
    }
}

#[cfg(test)]
mod tests {
    use crate::alignment::Alignment;
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn lleech_poisons_host_survives_own_execution_and_dies_with_host() {
        let (mut g, [lleech]) = TestGame::new([Lleech], 5);
        let [t1, t2] = g.players(GenericTown);

        // Night 1: Lleech chooses t1 as host -> t1 is poisoned.
        g.night(|n| {
            n.point(lleech, t1);
        }).unwrap();
        let host_poisoned = g.droisoned(t1);
        let other_poisoned = g.droisoned(t2);
        g.assert_true(&host_poisoned);
        g.assert_false(&other_poisoned);

        // Day 1: Executing Lleech while host is alive does NOT kill Lleech!
        g.day(|d| {
            d.execute(lleech);
        }).unwrap();
        g.assert_alive(lleech);
        g.assert_ongoing();

        // Night 2: Lleech kills t2 (t2 dies, not poisoned).
        g.night(|n| {
            n.point(lleech, t2);
        }).unwrap();
        g.assert_dead(t2);
        g.assert_alive(lleech);

        // Day 2: Executing host t1 kills BOTH t1 and Lleech -> Good wins!
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_dead(lleech);
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn lleech_must_wake_night_1() {
        let (mut g, _) = TestGame::new([Lleech], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn lleech_must_wake_night_2() {
        let (mut g, [lleech]) = TestGame::new([Lleech], 5);
        let t1 = g.player(GenericTown);
        g.night(|n| {
            n.point(lleech, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn poisoned_lleech_loses_immortality_and_host_poison() {
        let (mut g, [lleech, poisoner]) = TestGame::new([Lleech, Poisoner], 5);
        let [t1, t2] = g.players(GenericTown);

        // Night 1: Lleech acts before Poisoner -> picks t1 as host; Poisoner picks t2.
        g.night(|n| {
            n.point(lleech, t1);
            n.point(poisoner, t2);
        }).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Poisoner poisons Lleech -> t1 is temporarily healthy AND Lleech can die!
        g.night(|n| {
            n.point(poisoner, lleech);
            n.point(lleech, t2);
        }).unwrap();
        g.assert_alive(t2);
        let host_poisoned = g.droisoned(t1);
        g.assert_false(&host_poisoned);

        g.day(|d| {
            d.execute(lleech);
        }).unwrap();
        g.assert_dead(lleech);
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn lleech_mastermind_jinx_keeps_lleech_alive_without_ability_for_extra_day() {
        let (mut g, [lleech, _mm]) = TestGame::new([Lleech, Mastermind], 5);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(lleech, t1);
        }).unwrap();
        // Day 1: Host t1 dies by execution -> Mastermind jinx keeps Lleech alive without ability!
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_alive(lleech);
        g.assert_ongoing();

        // Extra night: Lleech has no ability and does NOT wake.
        g.night(|_| {}).unwrap();

        // Extra day: Executing a good player (t2) -> Evil wins!
        g.day(|d| {
            d.execute(t2);
        }).unwrap();
        g.assert_wins(Alignment::Evil);
    }

    #[test]
    fn lleech_choosing_dead_host_dies_immediately() {
        let (mut g, [barber, lleech]) = TestGame::new([Barber, Lleech], 6);
        let [t1, t2, _] = g.players(GenericTown);

        // Night 1: Lleech chooses t1 as host.
        g.night(|n| {
            n.point(lleech, t1);
        }).unwrap();
        // Day 1: execute Barber -> Barber dies and triggers swap tonight.
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        g.assert_dead(barber);

        // Night 2: Lleech attacks self (immortal while host t1 lives), swaps self with t2,
        // and the new Lleech (t2) chooses dead Barber as host -> t2 dies immediately -> Good wins!
        g.night(|n| {
            n.point(lleech, lleech);
            n.barber_swap(lleech, lleech, t2);
            n.point(t2, barber);
        }).unwrap();
        g.assert_dead(t2);
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn lleech_targeting_self_as_host_poisons_self_and_loses_immortality() {
        let (mut g, [lleech]) = TestGame::new([Lleech], 5);

        g.night(|n| {
            n.point(lleech, lleech);
        }).unwrap();
        let self_poisoned = g.droisoned(lleech);
        g.assert_true(&self_poisoned);

        // Poisoned Lleech loses immortality and dies when executed.
        g.day(|d| {
            d.execute(lleech);
        }).unwrap();
        g.assert_dead(lleech);
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn lleech_mastermind_jinx_poisoned_mastermind_marks_abnormal_and_kills_lleech() {
        let (mut g, [lleech, mm, poisoner]) = TestGame::new([Lleech, Mastermind, Poisoner], 10);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(lleech, t1);
            n.point(poisoner, mm);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_dead(lleech);
        g.assert_wins(Alignment::Good);
        let mm_abnormal = g.game.player(mm).abnormal_today.clone();
        g.assert_true(&mm_abnormal);
    }

    #[test]
    fn lleech_mastermind_jinx_mastermind_poisoned_on_extra_night_wins_for_good() {
        let (mut g, [lleech, mm, poisoner]) = TestGame::new([Lleech, Mastermind, Poisoner], 10);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(lleech, t1);
            n.point(poisoner, t2);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_alive(lleech);
        g.assert_ongoing();

        // Extra night: Poisoner poisons Mastermind -> disabled Lleech no longer keeps Evil alive -> Good wins!
        g.night(|n| {
            n.point(poisoner, mm);
        }).unwrap();
        g.assert_wins(Alignment::Good);
    }
}
