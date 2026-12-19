use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Bool;

/// Fool: The first time you die, you don't.
pub struct Fool;

impl CharacterBehavior for Fool {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn on_try_kill(game: &mut Game, target: PlayerId, _source: KillSource) -> Bool {
        game.consume_ability(target, Ability::Fool, |g, succeeded| {
            g.when(!&succeeded, |g| g.mark_abnormal(target));
            succeeded
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn fool_survives_first_death_and_dies_on_second() {
        let (mut g, [fool]) = TestGame::new([Fool], 5);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        // Day 1: execute Fool -> survives first death!
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g.assert_alive(fool);

        // Night 2: Demon attacks Fool -> dies on second attempt!
        g.night(|n| {
            n.point(demon, fool);
        }).unwrap();
        g.assert_dead(fool);
    }

    #[test]
    fn poisoned_fool_dies_on_first_attempt() {
        let (mut g, [fool, poisoner]) = TestGame::new([Fool, Poisoner], 5);

        g.night(|n| {
            n.point(poisoner, fool);
        }).unwrap();
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g.assert_dead(fool);
    }
}
