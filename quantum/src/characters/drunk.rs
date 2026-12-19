use crate::characters::{Ability, Character, CharacterBehavior, CharacterType};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Bool;

/// Drunk: You do not know you are the Drunk. You think you are a Townsfolk character,
/// but you are not.
pub struct Drunk;

impl CharacterBehavior for Drunk {
    const TYPE: CharacterType = CharacterType::Outsider;

    fn on_ability_init(game: &mut Game, player: PlayerId) {
        let townsfolk: Vec<Ability> = game.script.townsfolk.iter().map(|tf| tf.ability()).collect();
        let fake = game.fresh_choice(&townsfolk);
        game.grant_illusion(player, Ability::Drunk, &fake);
    }

    fn setup(game: &mut Game, bluffs: &[Character]) {
        // The starting Drunk's bag token cannot be a Demon bluff or an in-play Townsfolk.
        for p in game.player_ids() {
            game.when(game.player(p).character.is(Character::Drunk), |g| {
                let fake = g.player(p).granted_ability(Ability::Drunk);
                g.forbid(fake.satisfies(|ab| {
                    let ch = ab.character();
                    Bool::from(bluffs.contains(&ch)) | g.is_in_play(ch)
                }));
            });
        }
    }

    fn night(game: &mut Game, p: PlayerId) {
        if game.is_first_night() {
            return;
        }
        // Runs at the end of `NIGHT_ORDER`: refreshes the Townsfolk illusion for a *granted*
        // Drunk ability (e.g. Cannibal after eating Drunk) for the upcoming day + next night,
        // without disturbing a starting Drunk's bag illusion or daytime Gossip tokens.
        let granted_drunk = game.player(p).is_alive()
            & game.player(p).has_ability(Ability::Drunk)
            & !game.player(p).character.is(Character::Drunk);
        game.when(granted_drunk, |g| Self::on_ability_init(g, p));
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::Analysis;
    use crate::characters::{Ability, Character::*};
    use crate::game::Game;
    use crate::player::{PlayerId, StartingRole::*};
    use crate::sat::Sym;
    use crate::script::Script;
    use crate::testutil::TestGame;

    #[test]
    fn drunk_thinks_they_are_out_of_play_non_bluff_townsfolk() {
        // Clockmaker is a bluff, GenericTown is in play -> Drunk MUST think she's Empath.
        let script = Script::new(&[Clockmaker, Empath, GenericTown, Drunk, GenericMinion, GenericDemon]);
        let mut g = Game::new(
            script,
            &[
                ("P1", Demon { bluffs: vec![Clockmaker] }),
                ("P2", Minion),
                ("P3", Good),
                ("P4", Good),
                ("P5", Good),
                ("P6", Good),
            ],
        );
        let [_, _, drunk, t1, t2, t3] = std::array::from_fn(PlayerId::from_index);
        let is_drunk = g.player(drunk).character.is(Drunk);
        g.require(is_drunk);
        for p in [t1, t2, t3] {
            let is_town = g.player(p).character.is(GenericTown);
            g.require(is_town);
        }

        // Drunk wakes as Empath and can receive arbitrary false info (e.g. 3).
        g.night(|n| {
            n.learn_number(drunk, 3);
        })
        .unwrap();
        let thinks = g.player(drunk).granted_ability(Ability::Drunk);
        assert_eq!(Analysis::possible_values(&mut g, &thinks), vec![Ability::Empath]);

        // Drunk pretending to be Empath MUST wake each night.
        g.day(|_| {}).unwrap();
        assert!(g.night(|_| {}).is_err());
    }

    #[test]
    fn drunk_thinking_they_are_fool_does_not_survive_death() {
        let (mut g, [drunk]) = TestGame::new_with_out_of_play([Drunk], &[Fool], 6);

        g.night(|_| {}).unwrap();
        let thinks = g.game.player(drunk).granted_ability(Ability::Drunk);
        assert_eq!(Analysis::possible_values(&mut g, &thinks), vec![Ability::Fool]);
        g.day(|d| {
            d.execute(drunk);
        }).unwrap();
        g.assert_dead(drunk);
    }

    #[test]
    fn mid_game_drunk_gain_initializes_townsfolk_illusion() {
        let (mut g, [target]) = TestGame::new([GenericTown], 5);

        g.grant_ability(target, Ability::GenericTown, &Sym::constant(Ability::Drunk));
        g.night(|_| {}).unwrap();
        let droisoned = g.droisoned(target);
        g.assert_true(&droisoned);
        let thinks = g.game.player(target).granted_ability(Ability::Drunk);
        assert!(!Analysis::possible_values(&mut g, &thinks).is_empty());
    }

    #[test]
    fn drunk_under_vortox_can_receive_true_info() {
        // Drunk (seat 1) thinks they are out-of-play Empath; sits next to Vortox (seat 2) -> true is 1.
        // Because Drunk is NOT a real Townsfolk, Vortox does not invert Drunk's info, so true 1 is allowed!
        let (mut g, [drunk, _vortox]) =
            TestGame::new_with_out_of_play([Drunk, Vortox], &[Empath], 6);

        g.night(|n| {
            n.learn_number(drunk, 1);
        }).unwrap();
    }

    #[test]
    fn drunk_thinking_they_are_ravenkeeper_can_learn_false_role() {
        let (mut g, [drunk]) = TestGame::new_with_out_of_play([Drunk], &[Ravenkeeper], 6);
        let demon = g.player(GenericDemon);

        // Demon kills Drunk-Ravenkeeper at night -> wakes as Ravenkeeper* and can learn a false role.
        g.night(|n| {
            n.point(demon, drunk);
            n.point(drunk, demon);
            n.learn_character(drunk, GenericTown);
        }).unwrap();
        g.assert_dead(drunk);
    }
}
