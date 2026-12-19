use crate::characters::{Ability, Character, CharacterBehavior, CharacterType};
use crate::events::Day;
use crate::game::Game;
use crate::sat::{Bool, Sym};

/// Damsel: All Minions know a Damsel is in play. If a Minion publicly guesses you (once),
/// your team loses.
pub struct Damsel;

impl CharacterBehavior for Damsel {
    const TYPE: CharacterType = CharacterType::Outsider;

    fn setup(game: &mut Game, _bluffs: &[Character]) {
        game.when(game.is_in_play(Character::Damsel), |g| {
            for m in g.player_ids() {
                g.when(g.player(m).is_minion(), |g| {
                    g.expect_character(m, Ability::Damsel, &Bool::TRUE, |_| {
                        Sym::constant(Character::Damsel)
                    });
                });
            }
        });
    }

    fn day(game: &mut Game, day: &Day) {
        for &(guesser, target) in day.damsel_guesses() {
            game.when(game.player(guesser).is_minion(), |g| {
                for p in g.player_ids() {
                    g.consume_ability(p, Ability::Damsel, |g, succeeded| {
                        if p == target {
                            g.when(succeeded.clone(), |g| g.evil_wins());
                            g.when(!succeeded, |g| g.mark_abnormal(p));
                        }
                    });
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::alignment::Alignment;
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn damsel_valid_minion_guess_wins_for_evil() {
        let (mut g, [damsel]) = TestGame::new([Damsel], 6);
        let minion = g.player(GenericMinion);

        g.night(|n| {
            n.learn_character(minion, Damsel);
        }).unwrap();
        g.day(|d| {
            d.damsel_guess(minion, damsel);
        }).unwrap();
        g.assert_wins(Alignment::Evil);
    }

    #[test]
    fn damsel_minions_must_learn_damsel_on_night_1() {
        let (mut g, [_damsel]) = TestGame::new([Damsel], 6);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn damsel_out_of_play_rejects_minion_learning_damsel() {
        let (mut g, _) = TestGame::new_with_out_of_play([], &[Damsel], 5);
        let minion = g.player(GenericMinion);
        assert!(g.night(|n| {
            n.learn_character(minion, Damsel);
        }).is_err());
    }

    #[test]
    fn damsel_wrong_minion_guess_spends_opportunity() {
        let (mut g, [damsel]) = TestGame::new([Damsel], 6);
        let (minion, t1) = (g.player(GenericMinion), g.player(GenericTown));

        g.night(|n| {
            n.learn_character(minion, Damsel);
        }).unwrap();
        g.day(|d| {
            d.damsel_guess(minion, t1);
        }).unwrap();
        g.assert_ongoing();

        // Second guess on the real Damsel fails because the one-time guess was spent.
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.damsel_guess(minion, damsel);
        }).unwrap();
        g.assert_ongoing();
    }

    #[test]
    fn damsel_poisoned_guess_spends_without_winning() {
        let (mut g, [damsel, poisoner]) = TestGame::new([Damsel, Poisoner], 6);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.learn_character(poisoner, Damsel);
            n.point(poisoner, damsel);
        }).unwrap();
        g.day(|d| {
            d.damsel_guess(poisoner, damsel);
        }).unwrap();
        g.assert_ongoing();

        // Poisoner moves off Damsel on Night 2, but the Damsel guess is already spent.
        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        g.day(|d| {
            d.damsel_guess(poisoner, damsel);
        }).unwrap();
        g.assert_ongoing();
    }

    #[test]
    fn damsel_non_minion_guess_does_not_spend() {
        let (mut g, [damsel]) = TestGame::new([Damsel], 6);
        let (minion, t1) = (g.player(GenericMinion), g.player(GenericTown));

        g.night(|n| {
            n.learn_character(minion, Damsel);
        }).unwrap();
        g.day(|d| {
            d.damsel_guess(t1, damsel);
        }).unwrap();
        g.assert_ongoing();

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.damsel_guess(minion, damsel);
        }).unwrap();
        g.assert_wins(Alignment::Evil);
    }
}
