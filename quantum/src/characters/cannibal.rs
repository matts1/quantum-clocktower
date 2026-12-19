use crate::characters::{Ability, Character, CharacterBehavior, CharacterType};
use crate::events::Day;
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::Bool;

/// Cannibal: You have the ability of the recently killed executee. If they are evil,
/// you are poisoned until a good player dies by execution.
pub struct Cannibal;

impl Cannibal {
    fn apply_recent_executee(game: &mut Game, p: PlayerId) {
        let active =
            game.player(p).wakes_as(Ability::Cannibal) & game.recent_executee_character.is_some();
        game.when(active, |g| {
            let evil = g.recent_executee_evil.clone();
            // Good executee: remove self-poison and grant their ability
            // (inherits `real = false` automatically when `p` is an illusion Cannibal, e.g. Drunk).
            g.when(!&evil, |g| {
                let gained = g
                    .recent_executee_character
                    .only_when(&!g.recent_executee_character.is(Character::Cannibal))
                    .map(Character::ability);
                g.remove_token(p, Ability::Cannibal, Reminder::SelfPoisoned);
                g.grant_ability(p, Ability::Cannibal, &gained);
            });
            // Evil executee: self-poison and revoke any previously granted ability.
            g.when(evil, |g| {
                g.place_token(p, Ability::Cannibal, Reminder::SelfPoisoned);
                g.revoke_ability(p, Ability::Cannibal);
            });
        });
    }

    fn refresh_evil_illusion(game: &mut Game, p: PlayerId) {
        let self_poisoned = game.player(p).wakes_as(Ability::Cannibal)
            & game
                .player(p)
                .has_token(Ability::Cannibal, Reminder::SelfPoisoned);
        game.when(self_poisoned, |g| {
            let fake_townsfolk: Vec<Ability> = g
                .script
                .townsfolk
                .iter()
                .copied()
                .filter(|&tf| tf != Character::Cannibal)
                .map(Character::ability)
                .collect();
            // Storyteller may pretend Cannibal gained a Townsfolk ability, or leave them asleep.
            let fake = g.storyteller_maybe_choose(&fake_townsfolk);
            g.grant_illusion(p, Ability::Cannibal, &fake);
        });
    }
}

impl CharacterBehavior for Cannibal {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn on_ability_init(game: &mut Game, player: PlayerId) {
        Self::apply_recent_executee(game, player);
        Self::refresh_evil_illusion(game, player);
    }

    fn dusk(game: &mut Game, _day: &Day) {
        game.when(game.executed_died_today.clone(), |g| {
            for p in g.player_ids() {
                Self::apply_recent_executee(g, p);
            }
        });
    }

    fn night(game: &mut Game, p: PlayerId) {
        Self::refresh_evil_illusion(game, p);
    }
}

impl Game {
    /// True if `p` currently has the Cannibal ability and is self-poisoned from eating an evil
    /// executee (internally droisoned — skipped by Mathematician).
    pub fn cannibal_self_poisoned(&self, p: PlayerId) -> Bool {
        self.player(p).has_ability(Ability::Cannibal)
            & self
                .player(p)
                .has_token(Ability::Cannibal, Reminder::SelfPoisoned)
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::Analysis;
    use crate::characters::{Ability, Character::*};
    use crate::reminder::Reminder;
    use crate::testutil::TestGame;

    #[test]
    fn cannibal_gains_good_executee_ability_and_replaces_it_on_next_execution() {
        let (mut g, [cannibal, cm, empath]) = TestGame::new([Cannibal, Clockmaker, Empath], 6);

        // Night 1: Clockmaker learns 1, Empath learns 0 (seat 2 cm, seat 4 GenericTown).
        g.night(|n| {
            n.learn_number(cm, 1);
            n.learn_number(empath, 0);
        }).unwrap();
        // Day 1: execute Clockmaker -> Cannibal gains Clockmaker ability!
        g.day(|d| {
            d.execute(cm);
        }).unwrap();
        g.assert_dead(cm);

        // Night 2: Cannibal wakes as Clockmaker and learns true distance 1!
        g.night(|n| {
            n.learn_number(cannibal, 1);
            n.learn_number(empath, 0);
        }).unwrap();

        // Day 2: execute Empath -> Cannibal loses Clockmaker and gains Empath!
        g.day(|d| {
            d.execute(empath);
        }).unwrap();
        g.assert_dead(empath);

        // Night 3: Cannibal (seat 1) wakes as Empath! Alive neighbors are seat 4 (GenericTown)
        // and seat 6 (GenericDemon) -> 1 evil neighbor.
        g.night(|n| {
            n.learn_number(cannibal, 1);
        }).unwrap();
    }

    #[test]
    fn cannibal_sober_rejects_wrong_info_from_gained_ability() {
        let (mut g, [cannibal, cm]) = TestGame::new([Cannibal, Clockmaker], 5);

        g.night(|n| {
            n.learn_number(cm, 1);
        }).unwrap();
        g.day(|d| {
            d.execute(cm);
        }).unwrap();
        // True Clockmaker distance is 1 -> learning 2 is rejected!
        assert!(g.night(|n| {
            n.learn_number(cannibal, 2);
        }).is_err());
    }

    #[test]
    fn cannibal_does_not_gain_ability_when_executee_survives() {
        let (mut g, [cannibal, fool]) = TestGame::new([Cannibal, Fool], 5);

        g.night(|_| {}).unwrap();
        // Fool survives execution -> Cannibal does NOT gain Fool ability!
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g.assert_alive(fool);

        // Executing Cannibal next day kills Cannibal immediately (no Fool save).
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(cannibal);
        }).unwrap();
        g.assert_dead(cannibal);
    }

    #[test]
    fn cannibal_eating_evil_self_poisons_and_allows_fake_townsfolk_wake_or_sleep() {
        let (mut g, [cannibal, empath]) = TestGame::new([Cannibal, Empath], 5);
        let minion = g.player(GenericMinion);

        g.night(|n| {
            n.learn_number(empath, 0);
        }).unwrap();
        // Day 1: execute Minion (evil) -> Cannibal is self-poisoned!
        g.day(|d| {
            d.execute(minion);
        }).unwrap();
        g.assert_dead(minion);
        let self_p = g.droisoned(cannibal);
        let int_p = g.internally_droisoned(cannibal);
        g.assert_true(&self_p);
        g.assert_true(&int_p);

        // Night 2: Storyteller can pretend Cannibal gained Empath and feed arbitrary false info!
        g.night(|n| {
            n.learn_number(cannibal, 3);
            n.learn_number(empath, 0);
        }).unwrap();

        // Day 2: nobody executed -> Night 3: Storyteller can also leave Cannibal asleep!
        g.day(|_| {}).unwrap();
        g.night(|n| {
            n.learn_number(empath, 0);
        }).unwrap();

        // Day 3: execute Empath (Good) -> cures Cannibal's self-poison and grants real Empath!
        g.day(|d| {
            d.execute(empath);
        }).unwrap();
        let still_p = g.droisoned(cannibal);
        g.assert_false(&still_p);

        // Night 4: sober Cannibal-Empath MUST learn true count 1 (seat 3 GenericTown, seat 5 Demon).
        g.night(|n| {
            n.learn_number(cannibal, 1);
        }).unwrap();
    }

    #[test]
    fn cannibal_eating_drunk_becomes_externally_droisoned_with_townsfolk_illusion() {
        // Fool is out of play so Drunk thinks they are Fool (no Night 1 wake); Empath is also
        // on the script so Cannibal-Drunk can wake as Empath on Night 2.
        let (mut g, [cannibal, drunk]) =
            TestGame::new_with_out_of_play([Cannibal, Drunk], &[Fool, Empath], 6);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(drunk);
        }).unwrap();
        g.assert_dead(drunk);
        let dr = g.droisoned(cannibal);
        let int_p = g.internally_droisoned(cannibal);
        g.assert_true(&dr);
        g.assert_false(&int_p);

        // Night 2: Cannibal holding Drunk gets a fresh Townsfolk illusion and can wake as Empath
        // with false info (3).
        g.night(|n| {
            n.learn_number(cannibal, 3);
        }).unwrap();
        let thinks = g.game.player(cannibal).granted_ability(Ability::Drunk);
        assert!(!Analysis::possible_values(&mut g, &thinks).is_empty());
    }

    #[test]
    fn cannibal_eating_puzzlemaster_retains_puzzle_drunk_after_cannibal_dies() {
        let (mut g, [cannibal, pm, empath]) = TestGame::new([Cannibal, Puzzlemaster, Empath], 6);
        let demon = g.player(GenericDemon);

        // Night 1: Empath is healthy or PM's drunk; execute Puzzlemaster on Day 1.
        g.night(|n| {
            n.learn_number(empath, 0);
        }).unwrap();
        g.day(|d| {
            d.execute(pm);
        }).unwrap();
        g.assert_dead(pm);

        // Night 2: Cannibal initializes its Puzzlemaster drunk token before Demon kills Cannibal.
        g.night(|n| {
            n.point(demon, cannibal);
            n.learn_number(empath, 3);
        }).unwrap();
        g.assert_dead(cannibal);
        let cannibal_drunk = g
            .game
            .player(cannibal)
            .player_token(Ability::Puzzlemaster, Reminder::Poisoned);
        assert!(!Analysis::possible_values(&mut g, &cannibal_drunk).is_empty());

        // Even after Cannibal dies, Cannibal retains the Puzzlemaster ability — even after
        // `Analysis::narrow` prunes dead players!
        assert!(Analysis::narrow(&mut g).is_some());
        let still_has_pm = g.game.player(cannibal).has_ability(Ability::Puzzlemaster);
        g.assert_true(&still_has_pm);
        let empath_still_drunk = g.droisoned(empath);
        g.assert_true(&empath_still_drunk);
    }

    #[test]
    fn cannibal_eating_drunk_preserves_day_gossip_for_mathematician() {
        let (mut g, [cannibal, drunk]) =
            TestGame::new_with_out_of_play([Cannibal, Drunk], &[Fool, Gossip], 6);

        g.night(|_| {}).unwrap();
        // Day 1: execute Drunk -> Cannibal gains Drunk (Townsfolk illusion).
        g.day(|d| {
            d.execute(drunk);
        }).unwrap();
        g.night(|_| {}).unwrap();

        // Constrain Day 2's refreshed illusion to Gossip* (since non-Gossip statements are no-ops).
        let thinks_gossip = g
            .game
            .player(cannibal)
            .granted_ability(Ability::Drunk)
            .is(Ability::Gossip);
        g.require(thinks_gossip);

        // Day 2: Cannibal-Drunk makes a true Gossip statement.
        g.day(|d| {
            d.gossip(cannibal, |_| true);
        }).unwrap();
        // Night 3: Gossip::night runs before Drunk::night refreshes the illusion, so GossipTrue
        // is NOT wiped: Cannibal-Drunk fails to kill (Drunk jinx -> 1 abnormal for Mathematician).
        g.night(|_| {}).unwrap();
        let five_alive = g.living_count().is(5);
        g.assert_true(&five_alive);
        let math_one = g.math_number().is(1);
        g.assert_true(&math_one);
    }

    #[test]
    fn drunk_thinking_they_are_cannibal_gets_executee_illusion() {
        let (mut g, [drunk, empath]) =
            TestGame::new_with_out_of_play([Drunk, Empath], &[Cannibal], 6);

        // Night 1: real Empath (seat 2, between Drunk and GenericTown) learns 0.
        g.night(|n| {
            n.learn_number(empath, 0);
        }).unwrap();
        // Drunk thinks they are the out-of-play Cannibal.
        let thinks = g.game.player(drunk).granted_ability(Ability::Drunk);
        assert_eq!(Analysis::possible_values(&mut g, &thinks), vec![Ability::Cannibal]);
        // Day 1: execute Empath -> Drunk-Cannibal stacks illusion `[Drunk, Cannibal*, Empath*]`!
        g.day(|d| {
            d.execute(empath);
        }).unwrap();
        // Night 2: Drunk-Cannibal wakes as illusion Empath* and can learn false 3 (not real Empath).
        g.night(|n| {
            n.learn_number(drunk, 3);
        }).unwrap();
        let has_real_empath = g.game.player(drunk).has_ability(Ability::Empath);
        g.assert_false(&has_real_empath);
    }
}
