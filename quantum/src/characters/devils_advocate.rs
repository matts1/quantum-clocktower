use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::{Bool, Sym};

/// Devil's Advocate: Each night, choose a living player (different to last night):
/// if executed tomorrow, they don't die.
pub struct DevilsAdvocate;

impl CharacterBehavior for DevilsAdvocate {
    const TYPE: CharacterType = CharacterType::Minion;

    fn night(game: &mut Game, p: PlayerId) {
        let last_target = game
            .player(p)
            .player_token(Ability::DevilsAdvocate, Reminder::LastTarget);
        game.remove_token(p, Ability::DevilsAdvocate, Reminder::Protected);
        game.remove_token(p, Ability::DevilsAdvocate, Reminder::LastTarget);

        game.use_ability(p, Ability::DevilsAdvocate, |g, succeeded| {
            g.expect_point(p, |g, target| {
                g.require(g.player(target).is_alive());
                g.require(!last_target.is(target));
                g.place_player_token(
                    p,
                    Ability::DevilsAdvocate,
                    Reminder::LastTarget,
                    &Sym::constant(target),
                );
                g.when(succeeded.clone(), |g| {
                    g.place_player_token(
                        p,
                        Ability::DevilsAdvocate,
                        Reminder::Protected,
                        &Sym::constant(target),
                    );
                });
            });
        });
    }

    fn on_try_kill(game: &mut Game, target: PlayerId, source: KillSource) -> Bool {
        if source != KillSource::Execution {
            return Bool::FALSE;
        }
        let mut saved = Bool::FALSE;
        for da in game.player_ids() {
            saved = saved
                | game.use_ability(da, Ability::DevilsAdvocate, |g, succeeded| {
                    let chosen = g
                        .player(da)
                        .player_token(Ability::DevilsAdvocate, Reminder::LastTarget)
                        .is(target);
                    let protected = g
                        .player(da)
                        .player_token(Ability::DevilsAdvocate, Reminder::Protected)
                        .is(target);
                    let da_saved = succeeded & protected;
                    g.when(chosen & !&da_saved, |g| g.mark_abnormal(da));
                    da_saved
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
    fn devils_advocate_protects_target_from_execution_and_cannot_repeat() {
        let (mut g, [da]) = TestGame::new([DevilsAdvocate], 5);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(da, t1);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_alive(t1);

        // Night 2: picking t1 twice in a row is forbidden!
        assert!(g.night(|n| {
            n.point(da, t1);
        }).is_err());
    }

    #[test]
    fn devils_advocate_does_not_protect_unchosen_player() {
        let (mut g, [da]) = TestGame::new([DevilsAdvocate], 5);
        let [t1, t2] = g.players(GenericTown);

        g.night(|n| {
            n.point(da, t1);
        }).unwrap();
        g.day(|d| {
            d.execute(t2);
        }).unwrap();
        g.assert_dead(t2);
    }

    #[test]
    fn devils_advocate_must_wake_night_1() {
        let (mut g, _) = TestGame::new([DevilsAdvocate], 5);
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn devils_advocate_does_not_protect_from_demon() {
        let (mut g, [da]) = TestGame::new([DevilsAdvocate], 5);
        let (demon, t1) = (g.player(GenericDemon), g.player(GenericTown));

        g.night(|n| {
            n.point(da, t1);
            n.point(demon, t1);
        }).unwrap();
        g.assert_dead(t1);
    }

    #[test]
    fn devils_advocate_cannot_pick_dead_player() {
        let (mut g, [da]) = TestGame::new([DevilsAdvocate], 5);
        let (t1, demon) = (g.player(GenericTown), g.player(GenericDemon));

        g.night(|n| {
            n.point(da, demon);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        assert!(g.night(|n| {
            n.point(da, t1); // t1 is dead!
        }).is_err());
    }

    #[test]
    fn devils_advocate_poisoned_by_pukka_fails_to_protect() {
        let (mut g, [da, pukka]) = TestGame::new([DevilsAdvocate, Pukka], 5);
        let t1 = g.player(GenericTown);

        // Night 1: DA picks t1, then Pukka poisons DA -> DA is poisoned on Day 1!
        g.night(|n| {
            n.point(da, t1);
            n.point(pukka, da);
        }).unwrap();
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_dead(t1);
    }
}
