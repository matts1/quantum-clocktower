use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::{Bool, Sym};

/// Clockmaker: You start knowing how many steps from the Demon to its nearest Minion.
pub struct Clockmaker;

impl CharacterBehavior for Clockmaker {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn night(game: &mut Game, p: PlayerId) {
        game.consume_ability(p, Ability::Clockmaker, |g, succeeded| {
            g.expect_number(p, Ability::Clockmaker, &succeeded, |g| {
                g.clockmaker_number()
            });
        });
    }
}

impl Game {
    /// Shortest seat distance around the circle from the Demon to its nearest Minion.
    fn clockmaker_number(&self) -> Sym<usize> {
        let n = self.num_players();
        let max_dist = n / 2;
        let pair_at_dist = |d: usize| -> Bool {
            Bool::any(self.player_ids().flat_map(|a| {
                self.player_ids().filter_map(move |b| {
                    let raw = a.seat().abs_diff(b.seat());
                    let dist = raw.min(n - raw);
                    (dist == d).then(|| self.player(a).is_demon() & self.player(b).is_minion())
                })
            }))
        };

        let mut none_closer = Bool::TRUE;
        let mut choices = Vec::with_capacity(max_dist);
        for d in 1..=max_dist {
            let has_d = pair_at_dist(d);
            choices.push((d, &none_closer & &has_d));
            none_closer = none_closer & !has_d;
        }
        Sym::from_choices(choices)
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn clockmaker_number_wraps_around_circle() {
        // 6 players: Demon (seat 1), Minion (seat 5) -> min(4, 6 - 4) = 2.
        let (mut g, _) = TestGame::new(
            [GenericDemon, Clockmaker, GenericTown, GenericTown, GenericMinion],
            6,
        );
        let dist = g.clockmaker_number();
        g.assert_true(&dist.is(2));
    }

    #[test]
    fn clockmaker_learns_distance_once() {
        // Auto-fill places GenericMinion at seat 4 and GenericDemon at seat 5 -> distance 1.
        let (mut g, [cm]) = TestGame::new([Clockmaker], 5);
        g.night(|n| {
            n.learn_number(cm, 1);
        }).unwrap();

        // Clockmaker is one-shot and does NOT wake on Night 2.
        g.day(|_| {}).unwrap();
        assert!(g.night(|n| {
            n.learn_number(cm, 1);
        }).is_err());
    }

    #[test]
    fn clockmaker_rejects_wrong_distance_when_sober() {
        let (mut g, [cm]) = TestGame::new([Clockmaker], 5);
        assert!(g.night(|n| {
            n.learn_number(cm, 2);
        }).is_err());
    }

    #[test]
    fn clockmaker_must_wake_night_1() {
        let (mut g, _) = TestGame::new([Clockmaker], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn clockmaker_poisoned_can_receive_false_number() {
        let (mut g, [cm, poisoner]) = TestGame::new([Clockmaker, Poisoner], 5);
        g.night(|n| {
            n.point(poisoner, cm);
            n.learn_number(cm, 0);
        }).unwrap();
    }

    #[test]
    fn clockmaker_poisoned_must_still_wake() {
        let (mut g, [cm, poisoner]) = TestGame::new([Clockmaker, Poisoner], 5);
        assert!(g.night(|n| {
            n.point(poisoner, cm);
        }).is_err());
    }
}
