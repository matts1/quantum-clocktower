use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;

/// Gambler: Each night*, choose a player & guess their character: if you guess wrong, you die.
pub struct Gambler;

impl CharacterBehavior for Gambler {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        if game.is_first_night() {
            return;
        }
        game.use_ability(p, Ability::Gambler, |g, succeeded| {
            g.expect_gamble(p, |g, target, guess| {
                let wrong = !g.player(target).character.is(guess);
                g.when(wrong, |g| g.kill(Some(p), p, KillSource::Gamble, succeeded.clone()));
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn gambler_correct_guess_survives_and_wrong_guess_dies() {
        let (mut g, [gambler]) = TestGame::new([Gambler], 5);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        // Correct gamble -> survives.
        g.night(|n| {
            n.gamble(gambler, demon, GenericDemon);
        }).unwrap();
        g.assert_alive(gambler);

        // Wrong gamble -> dies.
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.gamble(gambler, demon, GenericTown);
        }).unwrap();
        g.assert_dead(gambler);
    }

    #[test]
    fn gambler_poisoned_survives_wrong_guess() {
        let (mut g, [gambler, poisoner]) = TestGame::new([Gambler, Poisoner], 5);
        let demon = g.player(GenericDemon);

        g.night(|n| {
            n.point(poisoner, demon);
        }).unwrap();
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.point(poisoner, gambler);
            n.gamble(gambler, demon, GenericTown);
        }).unwrap();
        g.assert_alive(gambler);
    }

    #[test]
    fn gambler_does_not_wake_night_1() {
        let (mut g, [gambler]) = TestGame::new([Gambler], 5);
        let demon = g.player(GenericDemon);
        assert!(g.night(|n| {
            n.gamble(gambler, demon, GenericDemon);
        }).is_err());
    }

    #[test]
    fn gambler_must_wake_night_2() {
        let (mut g, _) = TestGame::new([Gambler], 5);
        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap();
        assert!(g.night(|_| {}).is_err());
    }
}
