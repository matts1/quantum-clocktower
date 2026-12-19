use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Bool;

/// Barber: If you died today or tonight, the Demon may choose 2 players (not another Demon)
/// to swap characters.
pub struct Barber;

impl CharacterBehavior for Barber {
    const TYPE: CharacterType = CharacterType::Outsider;

    fn on_death(game: &mut Game, victim: PlayerId, _source: KillSource) {
        game.use_ability(victim, Ability::Barber, |g, succeeded| {
            g.when(succeeded.clone(), |g| {
                g.barber_triggered = Bool::ite(&g.path_cond, &Bool::TRUE, &g.barber_triggered);
            });
            g.when(!succeeded, |g| g.mark_abnormal(victim));
        });
    }

    fn night(game: &mut Game, p: PlayerId) {
        game.maybe_barber_swap(p, |g, p1, p2| {
            g.require(g.barber_triggered.clone());
            g.require(Bool::from(p1 != p2));
            g.require(g.player(p).is_alive());
            g.require(g.player(p).is_demon());
            for target in [p1, p2] {
                if target != p {
                    g.forbid(g.player(target).is_demon());
                }
            }
            g.swap_characters(p1, p2);
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn barber_swap_after_execution_gives_new_clockmaker_fresh_number() {
        let (mut g, [barber, cm]) = TestGame::new([Barber, Clockmaker], 6);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        // Night 1: original Clockmaker learns number (Minion seat 5 and Demon seat 6 -> distance 1).
        g.night(|n| {
            n.learn_number(cm, 1);
        }).unwrap();
        // Day 1: execute Barber -> Barber triggers tonight.
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        g.assert_dead(barber);

        // Night 2: Demon swaps Clockmaker with t1 -> t1 becomes Clockmaker and wakes tonight!
        g.night(|n| {
            n.barber_swap(demon, cm, t1);
            n.learn_number(t1, 1);
        }).unwrap();
        let t1_is_cm = g.game.player(t1).character.is(Clockmaker);
        let cm_is_gt = g.game.player(cm).character.is(GenericTown);
        g.assert_true(&t1_is_cm);
        g.assert_true(&cm_is_gt);
    }

    #[test]
    fn barber_swap_after_night_death_allows_demon_self_swap_and_lleech_new_host() {
        let (mut g, [barber, lleech]) = TestGame::new([Barber, Lleech], 6);
        let [t1, t2, t3] = g.players(GenericTown);

        // Night 1: Lleech chooses t1 as host.
        g.night(|n| {
            n.point(lleech, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Lleech kills Barber -> Barber triggers tonight -> Lleech swaps self with t1
        // (former host)! t1 is no longer poisoned by the old Lleech and immediately picks t2 as host!
        g.night(|n| {
            n.point(lleech, barber);
            n.barber_swap(lleech, lleech, t1);
            n.point(t1, t2);
        }).unwrap();
        g.assert_dead(barber);
        let t1_is_lleech = g.game.player(t1).character.is(Lleech);
        let t2_poisoned = g.droisoned(t2);
        let t1_poisoned = g.droisoned(t1);
        let t3_poisoned = g.droisoned(t3);
        g.assert_true(&t1_is_lleech);
        g.assert_true(&t2_poisoned);
        g.assert_false(&t1_poisoned);
        g.assert_false(&t3_poisoned);

        // Day 2 -> Night 3: new Lleech (t1) now kills normally (t3 dies).
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(t1, t3);
        }).unwrap();
        g.assert_dead(t3);
    }

    #[test]
    fn barber_swap_is_optional() {
        let (mut g, [barber]) = TestGame::new([Barber], 6);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        g.night(|_| {}).unwrap();
    }

    #[test]
    fn barber_cannot_swap_if_barber_did_not_die() {
        let (mut g, [_barber]) = TestGame::new([Barber], 6);
        let demon = g.player(GenericDemon);
        let [t1, t2] = g.players(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        assert!(g.night(|n| {
            n.barber_swap(demon, t1, t2);
        }).is_err());
    }

    #[test]
    fn barber_poisoned_on_death_cannot_swap() {
        let (mut g, [barber, poisoner]) = TestGame::new([Barber, Poisoner], 6);
        let demon = g.player(GenericDemon);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(poisoner, barber);
        }).unwrap();
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        assert!(g.night(|n| {
            n.point(poisoner, t1);
            n.barber_swap(demon, t1, t2);
        }).is_err());
    }

    #[test]
    fn barber_swap_rejects_same_player() {
        let (mut g, [barber]) = TestGame::new([Barber], 6);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        assert!(g.night(|n| {
            n.barber_swap(demon, t1, t1);
        }).is_err());
    }

    #[test]
    fn barber_swap_rejects_non_demon_actor() {
        let (mut g, [barber]) = TestGame::new([Barber], 6);
        let minion = g.player(GenericMinion);
        let [t1, t2] = g.players(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(barber);
        }).unwrap();
        assert!(g.night(|n| {
            n.barber_swap(minion, t1, t2);
        }).is_err());
    }

    #[test]
    fn barber_killed_by_gossip_triggers_swap() {
        let (mut g, [barber, gossip, cm]) = TestGame::new([Barber, Gossip, Clockmaker], 6);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.learn_number(cm, 1);
        }).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        // Night 2: Gossip runs before Barber -> in worlds where Gossip kills Barber, Demon swaps
        // Clockmaker and t1, and t1 wakes as the new Clockmaker!
        g.night(|n| {
            n.barber_swap(demon, cm, t1);
            n.learn_number(t1, 1);
        }).unwrap();
        g.assert_dead(barber);
    }

    #[test]
    fn multi_point_night_in_superposition_after_barber_swap() {
        use crate::game::Game;
        use crate::player::{PlayerId, StartingRole::*};
        use crate::script::Script;

        // P4 is in superposition of Monk or GenericTown; P1 is Lleech, P2 is GenericMinion, P3 is Barber.
        let script = Script::new(&[Monk, GenericTown, Barber, GenericMinion, Lleech]);
        let mut g = Game::new(
            script,
            &[
                ("P1", Demon { bluffs: vec![] }),
                ("P2", Minion),
                ("P3", Good),
                ("P4", Good),
                ("P5", Good),
                ("P6", Good),
            ],
        );
        let [p1, _p2, p3, p4, p5, p6] = std::array::from_fn(PlayerId::from_index);
        g.set_character(p3, Barber);

        g.night(|n| {
            n.point(p1, p5);
        })
        .unwrap();
        g.day(|d| {
            d.execute(p3);
        })
        .unwrap();

        // Night 2: P4 points twice — first as Monk (symbolic path_cond since P4 may or may not
        // be Monk), then Demon swaps P1 (Lleech) with P4 so P4 becomes Lleech and points a second
        // time to choose a host!
        g.night(|n| {
            n.point(p4, p5); // Monk protection (forces P4 to be Monk)
            n.point(p1, p6); // Lleech attack
            n.barber_swap(p1, p1, p4);
            n.point(p4, p5); // New Lleech host pick
        })
        .unwrap();
        let p4_is_lleech = g.player(p4).character.is(Lleech);
        assert!(g.solver.solve_assuming(&[&p4_is_lleech]));
    }
}
