use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::game::Game;
use crate::player::PlayerId;

/// Undertaker: Each night*, you learn which character died by execution today.
pub struct Undertaker;

impl CharacterBehavior for Undertaker {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        game.when(game.executed_died_today.clone(), |g| {
            g.use_ability(p, Ability::Undertaker, |g, succeeded| {
                g.expect_character(p, Ability::Undertaker, &succeeded, |g| {
                    g.executed_character_today.clone()
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    fn after_minion_execution() -> TestGame {
        let (mut g, _) = TestGame::new([Undertaker], 5);
        let minion = g.player(GenericMinion);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g
    }

    fn after_fool_survives_execution() -> TestGame {
        let (mut g, [_, fool]) = TestGame::new([Undertaker, Fool], 5);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g
    }

    fn after_town_execution_with_poisoner() -> TestGame {
        let (mut g, [_, poisoner]) = TestGame::new([Undertaker, Poisoner], 5);
        let [t1, t2] = g.players(GenericTown);
        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        g.day(|d| {
            d.execute(t2);
        }).unwrap();
        g
    }

    #[test]
    fn undertaker_learns_executed_character() {
        let mut g = after_minion_execution();
        let ut = g.player(Undertaker);
        g.night(|n| {
            n.learn_character(ut, GenericMinion);
        }).unwrap();
    }

    #[test]
    fn undertaker_rejects_wrong_character_when_sober() {
        let mut g = after_minion_execution();
        let ut = g.player(Undertaker);
        assert!(g.night(|n| {
            n.learn_character(ut, GenericTown);
        }).is_err());
    }

    #[test]
    fn undertaker_must_wake_after_execution() {
        let mut g = after_minion_execution();
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn undertaker_does_not_wake_night_1() {
        let (mut g, [ut]) = TestGame::new([Undertaker], 5);
        assert!(g.night(|n| {
            n.learn_character(ut, GenericTown);
        }).is_err());
    }

    #[test]
    fn undertaker_does_not_wake_if_nobody_died_by_execution() {
        let mut g = after_fool_survives_execution();
        let ut = g.player(Undertaker);
        assert!(g.night(|n| {
            n.learn_character(ut, Fool);
        }).is_err());
    }

    #[test]
    fn undertaker_stays_silent_if_nobody_died_by_execution() {
        let mut g = after_fool_survives_execution();
        g.night(|_| {}).unwrap();
    }

    #[test]
    fn undertaker_poisoned_can_learn_false_role() {
        let mut g = after_town_execution_with_poisoner();
        let (ut, poisoner) = (g.player(Undertaker), g.player(Poisoner));
        g.night(|n| {
            n.point(poisoner, ut);
            n.learn_character(ut, GenericDemon);
        }).unwrap();
    }

    #[test]
    fn undertaker_poisoned_must_still_wake() {
        let mut g = after_town_execution_with_poisoner();
        let (ut, poisoner) = (g.player(Undertaker), g.player(Poisoner));
        assert!(g.night(|n| {
            n.point(poisoner, ut);
        }).is_err());
    }
}
