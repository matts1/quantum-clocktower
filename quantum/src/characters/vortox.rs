use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Bool;

/// Vortox: Each night*, choose a player: they die. Townsfolk abilities yield false info.
/// Each day, if no-one is executed, evil wins.
pub struct Vortox;

impl CharacterBehavior for Vortox {
    const TYPE: CharacterType = CharacterType::Demon;

    fn night(game: &mut Game, p: PlayerId) {
        if game.is_first_night() {
            return;
        }
        game.use_ability(p, Ability::Vortox, |g, succeeded| {
            g.expect_point(p, |g, target| {
                g.kill(Some(p), target, KillSource::Demon, succeeded.clone());
            });
        });
    }

    fn dusk(game: &mut Game, day: &Day) {
        if day.executed().is_some() {
            return;
        }
        game.when(
            game.any_player(|p| game.works(p, Ability::Vortox)),
            |g| g.evil_wins(),
        );
    }
}

impl Game {
    /// True when a working Vortox ability forces `actor`'s Townsfolk `ability` to yield false info
    /// (prevented if `actor` is safe from the Demon via Monk).
    pub fn info_vortoxed(&self, actor: PlayerId, ability: Ability) -> Bool {
        if ability.character_type() != CharacterType::Townsfolk {
            return Bool::FALSE;
        }
        self.any_player(|p| self.works(p, Ability::Vortox)) & !self.monk_protected(actor)
    }

    /// Marks any alive Vortox as abnormal (called when a real Townsfolk receives true info
    /// despite Vortox being in play, e.g. due to Monk protection or a poisoned Vortox).
    pub fn vortox_abnormal(&mut self) {
        for v in self.player_ids() {
            let alive_vortox =
                self.player(v).is_alive() & self.player(v).has_ability(Ability::Vortox);
            self.when(alive_vortox, |g| g.mark_abnormal(v));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::alignment::Alignment;
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    fn vortox_clockmaker_game() -> TestGame {
        // True Clockmaker distance between Vortox (seat 1) and GenericMinion (seat 2) is 1.
        let (g, _) = TestGame::new([Vortox, GenericMinion, Clockmaker], 5);
        g
    }

    fn vortox_undertaker_after_minion_execution() -> TestGame {
        let (mut g, _) = TestGame::new([Vortox, Undertaker], 5);
        let minion = g.player(GenericMinion);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g
    }

    #[test]
    fn vortox_rejects_true_townsfolk_number() {
        let mut g = vortox_clockmaker_game();
        let cm = g.player(Clockmaker);
        assert!(g.night(|n| {
            n.learn_number(cm, 1);
        }).is_err());
    }

    #[test]
    fn vortox_accepts_false_townsfolk_number() {
        let mut g = vortox_clockmaker_game();
        let cm = g.player(Clockmaker);
        g.night(|n| {
            n.learn_number(cm, 2);
        }).unwrap();
    }

    #[test]
    fn vortox_rejects_true_townsfolk_character() {
        let mut g = vortox_undertaker_after_minion_execution();
        let (vortox, ut, t1) = (g.player(Vortox), g.player(Undertaker), g.player(GenericTown));
        assert!(g.night(|n| {
            n.point(vortox, t1);
            n.learn_character(ut, GenericMinion);
        }).is_err());
    }

    #[test]
    fn vortox_accepts_false_townsfolk_character() {
        let mut g = vortox_undertaker_after_minion_execution();
        let (vortox, ut, t1) = (g.player(Vortox), g.player(Undertaker), g.player(GenericTown));
        g.night(|n| {
            n.point(vortox, t1);
            n.learn_character(ut, GenericTown);
        }).unwrap();
    }

    #[test]
    fn vortox_wins_on_no_execution_but_not_when_execution_is_saved() {
        let (mut g, [vortox, da]) = TestGame::new([Vortox, DevilsAdvocate], 5);
        let [t1, t2, t3] = g.players(GenericTown);

        g.night(|n| {
            n.point(da, t1);
        }).unwrap();
        // Day 1: execute t1 (saved by DA) -> execution DID occur, so Vortox does NOT win!
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_ongoing();

        // Night 2: Vortox kills t3; Day 2: no execution -> Evil wins!
        g.night(|n| {
            n.point(da, t2);
            n.point(vortox, t3);
        }).unwrap();
        g.assert_dead(t3);

        g.day(|_| {}).unwrap();
        g.assert_wins(Alignment::Evil);
    }

    #[test]
    fn vortox_does_not_wake_night_1() {
        let (mut g, [vortox]) = TestGame::new([Vortox], 5);
        let t1 = g.player(GenericTown);
        assert!(g.night(|n| {
            n.point(vortox, t1);
        }).is_err());
    }

    #[test]
    fn vortox_must_wake_night_2() {
        let (mut g, _) = TestGame::new([Vortox], 5);
        let t1 = g.player(GenericTown);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        assert!(g.night(|_| {}).is_err());
    }
}
