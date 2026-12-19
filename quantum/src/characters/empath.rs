use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Sym;

/// Empath: Each night, you learn how many of your 2 alive neighbors are evil.
pub struct Empath;

impl CharacterBehavior for Empath {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        game.use_ability(p, Ability::Empath, |g, succeeded| {
            g.expect_number(p, Ability::Empath, &succeeded, |g| g.empath_number(p));
        });
    }
}

impl Game {
    /// Number of `p`'s 2 living neighbors that are Evil.
    fn empath_number(&self, p: PlayerId) -> Sym<usize> {
        let left = self.alive_neighbor(p, false);
        let right = self.alive_neighbor(p, true);
        let left_evil = left.satisfies(|id| self.player(id).is_evil());
        let right_evil = right.satisfies(|id| self.player(id).is_evil()) & !left.eq_sym(&right);
        Sym::count(&[left_evil, right_evil])
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn empath_number_passes_through_dead_neighbors() {
        let (mut g, [_, _, t1, empath, t2]) = TestGame::new(
            [GenericDemon, GenericMinion, GenericTown, Empath, GenericTown],
            5,
        );

        // Both neighbors (t1, t2) are Good -> 0.
        let n0 = g.empath_number(empath);
        g.assert_true(&n0.is(0));

        // Execute t2 -> clockwise living neighbor is now GenericDemon (Evil) -> 1.
        g.day(|d| {
            d.execute(t2);
        }).unwrap();
        let n1 = g.empath_number(empath);
        g.assert_true(&n1.is(1));

        // Execute t1 -> counterclockwise living neighbor is now GenericMinion (Evil) -> 2.
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        let n2 = g.empath_number(empath);
        g.assert_true(&n2.is(2));
    }

    #[test]
    fn empath_learns_evil_neighbor_count() {
        // Seat 1 = Empath, Seat 2 = GenericTown (Good), Seat 5 = GenericDemon (Evil) -> true is 1.
        let (mut g, [empath]) = TestGame::new([Empath], 5);
        g.night(|n| {
            n.learn_number(empath, 1);
        }).unwrap();
    }

    #[test]
    fn empath_rejects_wrong_number_when_healthy() {
        let (mut g, [empath]) = TestGame::new([Empath], 5);
        assert!(g.night(|n| {
            n.learn_number(empath, 0);
        }).is_err());
    }

    #[test]
    fn empath_must_wake_when_alive() {
        let (mut g, _) = TestGame::new([Empath], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn empath_poisoned_can_receive_false_number() {
        let (mut g, [empath, poisoner]) = TestGame::new([Empath, Poisoner], 5);
        g.night(|n| {
            n.point(poisoner, empath);
            n.learn_number(empath, 3);
        }).unwrap();
    }

    #[test]
    fn empath_poisoned_must_still_wake() {
        let (mut g, [empath, poisoner]) = TestGame::new([Empath, Poisoner], 5);
        assert!(g.night(|n| {
            n.point(poisoner, empath);
        }).is_err());
    }
}
