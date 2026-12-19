use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::Bool;

/// Lycanthrope (old ability): Each night*, choose a living player: if good, they die,
/// but they are the only player that can die tonight.
pub struct Lycanthrope;

impl CharacterBehavior for Lycanthrope {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        if game.is_first_night() {
            return;
        }
        game.use_ability(p, Ability::Lycanthrope, |g, succeeded| {
            g.expect_point(p, |g, target| {
                g.require(g.player(target).is_alive());
                g.when(g.player(target).is_good(), |g| {
                    g.kill(Some(p), target, KillSource::Lycanthrope, succeeded.clone());
                    g.when(!g.player(target).is_alive(), |g| {
                        g.place_token(p, Ability::Lycanthrope, Reminder::Active);
                    });
                });
            });
        });
    }

    fn day(game: &mut Game, _day: &Day) {
        game.clear_token(Ability::Lycanthrope, Reminder::Active);
    }

    fn on_try_kill(game: &mut Game, _target: PlayerId, source: KillSource) -> Bool {
        // Old Lycanthrope protects from *all* night deaths while Lycanthrope's ability works.
        if matches!(source, KillSource::Execution | KillSource::LleechHost) {
            return Bool::FALSE;
        }
        let mut saved = Bool::FALSE;
        for l in game.player_ids() {
            saved = saved
                | game.use_ability(l, Ability::Lycanthrope, |g, succeeded| {
                    let active = g.player(l).has_token(Ability::Lycanthrope, Reminder::Active);
                    g.when(!&succeeded & &active, |g| g.mark_abnormal(l));
                    succeeded & active
                });
        }
        saved
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn lycanthrope_does_not_wake_night_1() {
        let (mut g, [lycan]) = TestGame::new([Lycanthrope], 5);
        let t1 = g.player(GenericTown);
        assert!(g.night(|n| {
            n.point(lycan, t1);
        }).is_err());
    }

    #[test]
    fn lycanthrope_must_wake_night_2() {
        let (mut g, [_lycan]) = TestGame::new([Lycanthrope], 5);
        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn lycanthrope_kills_good_player_and_blocks_demon_kill_tonight() {
        let (mut g, [lycan]) = TestGame::new([Lycanthrope], 5);
        let [t1, t2] = g.players(GenericTown);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Lycanthrope kills t1 (good) -> Demon attack on t2 is blocked!
        g.night(|n| {
            n.point(lycan, t1);
            n.point(demon, t2);
        }).unwrap();
        g.assert_dead(t1);
        g.assert_alive(t2);
    }

    #[test]
    fn lycanthrope_picking_evil_does_not_kill_and_demon_still_kills() {
        let (mut g, [lycan]) = TestGame::new([Lycanthrope], 5);
        let t1 = g.player(GenericTown);
        let minion = g.player(GenericMinion);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Lycanthrope picks Minion (evil) -> Minion lives and Demon still kills t1.
        g.night(|n| {
            n.point(lycan, minion);
            n.point(demon, t1);
        }).unwrap();
        g.assert_alive(minion);
        g.assert_dead(t1);
    }

    #[test]
    fn lycanthrope_picking_unspent_fool_spends_fool_save_and_does_not_block_demon() {
        let (mut g, [lycan, fool]) = TestGame::new([Lycanthrope, Fool], 5);
        let t1 = g.player(GenericTown);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Lycanthrope picks Fool -> Fool survives (spending save), so Demon STILL kills t1!
        g.night(|n| {
            n.point(lycan, fool);
            n.point(demon, t1);
        }).unwrap();
        g.assert_alive(fool);
        g.assert_dead(t1);

        // Day 2: Fool's save was spent, so executing Fool now kills Fool.
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g.assert_dead(fool);
    }

    #[test]
    fn lycanthrope_cannot_choose_dead_player() {
        let (mut g, [lycan]) = TestGame::new([Lycanthrope], 5);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        assert!(g.night(|n| {
            n.point(lycan, t1);
        }).is_err());
    }

    #[test]
    fn poisoned_lycanthrope_does_not_kill_and_demon_still_kills() {
        let (mut g, [lycan, poisoner]) = TestGame::new([Lycanthrope, Poisoner], 5);
        let [t1, t2] = g.players(GenericTown);
        let demon = g.player(GenericDemon);

        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();

        g.night(|n| {
            n.point(poisoner, lycan);
            n.point(lycan, t1);
            n.point(demon, t2);
        }).unwrap();
        g.assert_alive(t1);
        g.assert_dead(t2);
    }

    #[test]
    fn pukka_poisoning_lycanthrope_allows_both_kills_tonight() {
        let (mut g, [lycan, pukka]) = TestGame::new([Lycanthrope, Pukka], 5);
        let [t1, t2] = g.players(GenericTown);

        // Night 1: Pukka poisons t1.
        g.night(|n| {
            n.point(pukka, t1);
        }).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Lycanthrope kills t2 (good), then Pukka chooses Lycanthrope -> poisons
        // Lycanthrope BEFORE killing t1, so Lycanthrope stops blocking kills and BOTH t2 and t1 die!
        g.night(|n| {
            n.point(lycan, t2);
            n.point(pukka, lycan);
        }).unwrap();
        g.assert_dead(t2);
        g.assert_dead(t1);
    }

    #[test]
    fn lycanthrope_targeting_self_dies_without_blocking_demon_kill() {
        let (mut g, [lycan]) = TestGame::new([Lycanthrope], 5);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        // Night 2: Lycanthrope picks self (good) -> dies immediately, so Demon's kill on t1 is NOT blocked!
        g.night(|n| {
            n.point(lycan, lycan);
            n.point(demon, t1);
        }).unwrap();
        g.assert_dead(lycan);
        g.assert_dead(t1);
    }
}
