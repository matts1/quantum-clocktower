use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Bool;

/// Tea Lady: If both your alive neighbors are good, they can't die.
pub struct TeaLady;

impl CharacterBehavior for TeaLady {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn on_try_kill(game: &mut Game, target: PlayerId, _source: KillSource) -> Bool {
        let mut saved = Bool::FALSE;
        for tl in game.player_ids() {
            saved = saved
                | game.use_ability(tl, Ability::TeaLady, |g, succeeded| {
                    let left = g.alive_neighbor(tl, false);
                    let right = g.alive_neighbor(tl, true);
                    let qualifies = (left.is(target) | right.is(target))
                        & left.satisfies(|id| g.player(id).is_good())
                        & right.satisfies(|id| g.player(id).is_good());
                    g.when(!&succeeded & &qualifies, |g| g.mark_abnormal(tl));
                    succeeded & qualifies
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
    fn tea_lady_does_not_protect_with_evil_neighbor() {
        // Seat 1 = TeaLady sits between seat 2 = GenericTown (Good) and seat 5 = GenericDemon (Evil).
        let (mut g, _) = TestGame::new([TeaLady], 5);
        let t1 = g.player(GenericTown);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
    }

    #[test]
    fn tea_lady_does_not_protect_self() {
        let (mut g, [_, tl, _]) = TestGame::new([GenericTown, TeaLady, GenericTown], 5);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(tl);
        }).unwrap();
        g.assert_dead(tl);
    }

    #[test]
    fn tea_lady_gains_protection_when_evil_neighbor_dies() {
        // 5 players: t1, Minion, TeaLady, t2, Demon.
        let (mut g, [_, minion, _, t2]) =
            TestGame::new([GenericTown, GenericMinion, TeaLady, GenericTown], 5);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        // Execute Minion -> TeaLady's living neighbors are now t1 (Good) and t2 (Good)!
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g.assert_dead(minion);

        // Night 2: Demon attacks t2 -> protected by Tea Lady!
        g.night(|n| {
            n.point(demon, t2);
        }).unwrap();
        g.assert_alive(t2);

        // Day 2: Execute t2 -> also protected from execution!
        g.day(|d| {
            d.execute(t2);
        }).unwrap();
        g.assert_alive(t2);
    }

    #[test]
    fn poisoned_tea_lady_fails_to_protect() {
        let (mut g, [t1, tl, _, poisoner]) =
            TestGame::new([GenericTown, TeaLady, GenericTown, Poisoner], 5);
        g.night(|n| {
            n.point(poisoner, tl);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
    }
}
