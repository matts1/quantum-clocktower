use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::{Bool, Sym};

/// Poisoner: Each night, choose a player: they are poisoned tonight and tomorrow day.
pub struct Poisoner;

impl CharacterBehavior for Poisoner {
    const TYPE: CharacterType = CharacterType::Minion;

    fn night(game: &mut Game, p: PlayerId) {
        game.remove_token(p, Ability::Poisoner, Reminder::Poisoned);
        game.use_ability(p, Ability::Poisoner, |g, succeeded| {
            g.expect_point(p, |g, target| {
                g.when(succeeded.clone(), |g| {
                    g.place_player_token(
                        p,
                        Ability::Poisoner,
                        Reminder::Poisoned,
                        &Sym::constant(target),
                    );
                });
                g.when(!&succeeded, |g| g.mark_abnormal(p));
            });
        });
    }
}

impl Game {
    /// True if `p` is currently poisoned by a working Poisoner, given `droisoned`.
    pub fn poisoner_poisons(&self, p: PlayerId, droisoned: &[Bool]) -> Bool {
        self.any_player(|q| {
            Bool::from(q != p)
                & self.works_with(q, Ability::Poisoner, droisoned)
                & self
                    .player(q)
                    .player_token(Ability::Poisoner, Reminder::Poisoned)
                    .is(p)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn poisoner_poisons_target_then_moves_next_night() {
        let (mut g, [poisoner, empath]) = TestGame::new([Poisoner, Empath], 5);
        let t1 = g.player(GenericTown);

        // Seat 2 = Empath sits between Poisoner (Evil) and GenericTown (Good) -> true is 1;
        // poisoned Empath can receive false 0.
        g.night(|n| {
            n.point(poisoner, empath);
            n.learn_number(empath, 0);
        }).unwrap();

        // Night 2: Poisoner moves to t1 -> Empath is healthy again so false 0 is rejected!
        g.day(|_| {}).unwrap();
        assert!(g.night(|n| {
            n.point(poisoner, t1);
            n.learn_number(empath, 0);
        }).is_err());
    }

    #[test]
    fn poisoner_must_wake_night_1() {
        let (mut g, _) = TestGame::new([Poisoner], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn poisoner_death_ends_poison_and_stops_waking() {
        let (mut g, [poisoner]) = TestGame::new([Poisoner], 5);
        let t1 = g.player(GenericTown);
        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        let poisoned = g.droisoned(t1);
        g.assert_true(&poisoned);

        g.day(|d| {
            d.execute(poisoner);
        }).unwrap();
        let poisoned_after = g.droisoned(t1);
        g.assert_false(&poisoned_after);

        // Dead Poisoner does NOT wake on Night 2.
        assert!(g.night(|n| {
            n.point(poisoner, t1);
        }).is_err());
    }

    #[test]
    fn poisoner_targeting_self_does_not_poison_self() {
        let (mut g, [poisoner]) = TestGame::new([Poisoner], 5);

        g.night(|n| {
            n.point(poisoner, poisoner);
        }).unwrap();
        let self_poisoned = g.droisoned(poisoner);
        g.assert_false(&self_poisoned);
    }
}
