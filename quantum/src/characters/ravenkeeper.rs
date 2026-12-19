use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;

/// Ravenkeeper: If you die at night, you are woken to choose a player: you learn their character.
pub struct Ravenkeeper;

impl CharacterBehavior for Ravenkeeper {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn on_death(game: &mut Game, victim: PlayerId, _source: KillSource) {
        if !game.is_night() {
            return;
        }
        game.use_ability(victim, Ability::Ravenkeeper, |g, succeeded| {
            g.expect_point(victim, |g, target| {
                g.expect_character(victim, Ability::Ravenkeeper, &succeeded, |g| {
                    g.player(target).character.clone()
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn ravenkeeper_killed_at_night_learns_chosen_character_and_can_pick_dead_player() {
        let (mut g, [rk]) = TestGame::new([Ravenkeeper], 5);
        let demon = g.player(GenericDemon);
        let minion = g.player(GenericMinion);

        g.night(|_| {}).unwrap();
        // Execute Minion so we can verify Ravenkeeper can choose a dead player.
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g.assert_dead(minion);

        g.night(|n| {
            n.point(demon, rk);
            n.point(rk, minion);
            n.learn_character(rk, GenericMinion);
        }).unwrap();
        g.assert_dead(rk);
    }

    #[test]
    fn ravenkeeper_rejects_wrong_character_when_sober() {
        let (mut g, [rk]) = TestGame::new([Ravenkeeper], 5);
        let demon = g.player(GenericDemon);
        let minion = g.player(GenericMinion);

        assert!(g.night(|n| {
            n.point(demon, rk);
            n.point(rk, minion);
            n.learn_character(rk, GenericTown);
        }).is_err());
    }

    #[test]
    fn ravenkeeper_must_wake_when_killed_at_night() {
        let (mut g, [rk]) = TestGame::new([Ravenkeeper], 5);
        let demon = g.player(GenericDemon);

        assert!(g.night(|n| {
            n.point(demon, rk);
        }).is_err());
    }

    #[test]
    fn ravenkeeper_does_not_wake_if_alive() {
        let (mut g, [rk]) = TestGame::new([Ravenkeeper], 5);
        let minion = g.player(GenericMinion);

        // Alive on Night 1: waking is rejected.
        assert!(g.night(|n| {
            n.point(rk, minion);
            n.learn_character(rk, GenericMinion);
        }).is_err());
    }

    #[test]
    fn ravenkeeper_executed_during_day_does_not_wake_at_night() {
        let (mut g, [rk]) = TestGame::new([Ravenkeeper], 5);
        let minion = g.player(GenericMinion);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(rk);
        }).unwrap();
        assert!(g.night(|n| {
            n.point(rk, minion);
            n.learn_character(rk, GenericMinion);
        }).is_err());
    }

    #[test]
    fn ravenkeeper_killed_by_pukka_is_poisoned_and_can_learn_false_role() {
        let (mut g, [rk, pukka]) = TestGame::new([Ravenkeeper, Pukka], 5);
        let t1 = g.player(GenericTown);
        let minion = g.player(GenericMinion);

        // Night 1: Pukka poisons Ravenkeeper.
        g.night(|n| {
            n.point(pukka, rk);
        }).unwrap();
        g.day(|_| {}).unwrap();

        // Night 2: Pukka poisons t1 and kills Ravenkeeper (still poisoned while dying!).
        g.night(|n| {
            n.point(pukka, t1);
            n.point(rk, minion);
            n.learn_character(rk, GenericTown);
        }).unwrap();
        g.assert_dead(rk);
    }

    #[test]
    fn ravenkeeper_under_vortox_must_learn_false_character() {
        let (mut g, [rk, vortox]) = TestGame::new([Ravenkeeper, Vortox], 5);
        let t1 = g.player(GenericTown);
        let minion = g.player(GenericMinion);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        assert!(g.night(|n| {
            n.point(vortox, rk);
            n.point(rk, minion);
            n.learn_character(rk, GenericMinion);
        }).is_err());
    }

    #[test]
    fn ravenkeeper_under_vortox_accepts_false_character() {
        let (mut g, [rk, vortox]) = TestGame::new([Ravenkeeper, Vortox], 5);
        let t1 = g.player(GenericTown);
        let minion = g.player(GenericMinion);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.night(|n| {
            n.point(vortox, rk);
            n.point(rk, minion);
            n.learn_character(rk, GenericTown);
        }).unwrap();
        g.assert_dead(rk);
    }
}
