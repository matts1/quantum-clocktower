use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::Bool;

/// Gossip: Each day, you may make a public statement. Tonight, if it was true, an alive player dies.
pub struct Gossip;

impl CharacterBehavior for Gossip {
    const TYPE: CharacterType = CharacterType::Townsfolk;

    fn day(game: &mut Game, day: &Day) {
        let mut seen: Vec<PlayerId> = Vec::new();
        for (speaker, statement) in day.gossips() {
            let speaker = *speaker;
            let is_gossip = game.player(speaker).wakes_as(Ability::Gossip);
            if seen.contains(&speaker) {
                game.forbid(is_gossip);
                continue;
            }
            seen.push(speaker);

            // Place GossipTrue when `speaker` is an alive Gossip (or Drunk/Cannibal illusion)
            // and their statement holds: if droisoned on Day but sober at Night, the kill still
            // fires. Non-Gossips and dead players may still make public statements with no effect.
            let was_true = statement(game);
            game.when(is_gossip & was_true, |g| {
                g.place_token(speaker, Ability::Gossip, Reminder::GossipTrue);
            });
        }
    }

    fn night(game: &mut Game, p: PlayerId) {
        let had_true_gossip = game.player(p).has_token(Ability::Gossip, Reminder::GossipTrue);
        game.remove_token(p, Ability::Gossip, Reminder::GossipTrue);
        game.when(had_true_gossip, |g| {
            g.use_ability(p, Ability::Gossip, |g, succeeded| {
                g.when(!&succeeded, |g| g.mark_abnormal(p));
                g.when(succeeded, |g| {
                    let candidates: Vec<PlayerId> = g
                        .player_ids()
                        .filter(|&q| !g.player(q).is_alive().is_const_false())
                        .collect();
                    let victim = g.fresh_choice(&candidates);
                    // Custom rule (character_reference.md): Gossip always targets an alive player.
                    g.require(victim.satisfies(|q| g.player(q).is_alive()));
                    for target in candidates {
                        g.when(victim.is(target), |g| {
                            g.kill(Some(p), target, KillSource::Gossip, Bool::TRUE);
                        });
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn gossip_true_statement_kills_an_alive_player() {
        let (mut g, [gossip]) = TestGame::new([Gossip], 5);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        g.night(|_| {}).unwrap();

        // Exactly 1 of the 5 alive players died from Gossip.
        let four_alive = g.living_count().is(4);
        g.assert_true(&four_alive);
    }

    #[test]
    fn gossip_false_statement_kills_nobody() {
        let (mut g, [gossip]) = TestGame::new([Gossip], 5);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| false);
        }).unwrap();
        g.night(|_| {}).unwrap();

        let five_alive = g.living_count().is(5);
        g.assert_true(&five_alive);
    }

    #[test]
    fn non_gossip_public_statement_kills_nobody() {
        let (mut g, [_gossip]) = TestGame::new([Gossip], 5);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.gossip(t1, |_| true);
        }).unwrap();
        g.night(|_| {}).unwrap();

        let five_alive = g.living_count().is(5);
        g.assert_true(&five_alive);
    }

    #[test]
    fn dead_gossip_public_statement_kills_nobody() {
        let (mut g, [gossip]) = TestGame::new([Gossip], 5);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(gossip);
        }).unwrap();
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        g.night(|_| {}).unwrap();

        // Only the executed Gossip is dead; the dead Gossip's statement kills nobody.
        let four_alive = g.living_count().is(4);
        g.assert_true(&four_alive);
    }

    #[test]
    fn gossip_two_statements_same_day_rejected() {
        let (mut g, [gossip]) = TestGame::new([Gossip], 5);

        g.night(|_| {}).unwrap();
        assert!(g.day(|d| {
            d.gossip(gossip, |_| true);
            d.gossip(gossip, |_| false);
        }).is_err());
    }

    #[test]
    fn gossip_poisoned_on_day_still_kills_if_sober_at_night() {
        let (mut g, [gossip, poisoner]) = TestGame::new([Gossip, Poisoner], 5);
        let t1 = g.player(GenericTown);

        // Night 1: Poisoner poisons Gossip (so Gossip is poisoned on Day 1).
        g.night(|n| {
            n.point(poisoner, gossip);
        }).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        // Night 2: Poisoner moves to t1 -> Gossip is sober at Gossip's night turn -> kills!
        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        let four_alive = g.living_count().is(4);
        g.assert_true(&four_alive);
    }

    #[test]
    fn gossip_poisoned_at_night_does_not_kill() {
        let (mut g, [gossip, poisoner]) = TestGame::new([Gossip, Poisoner], 5);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        g.night(|n| {
            n.point(poisoner, gossip);
        }).unwrap();
        let five_alive = g.living_count().is(5);
        g.assert_true(&five_alive);
    }

    #[test]
    fn gossip_killed_by_demon_before_gossip_turn_does_not_kill() {
        let (mut g, [gossip]) = TestGame::new([Gossip], 5);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        g.night(|n| {
            n.point(demon, gossip);
        }).unwrap();
        g.assert_dead(gossip);
        // Only Gossip died (4 alive), no extra Gossip kill.
        let four_alive = g.living_count().is(4);
        g.assert_true(&four_alive);
    }

    #[test]
    fn gossip_kill_blocked_by_lycanthrope_kill_tonight() {
        let (mut g, [gossip, lycan]) = TestGame::new([Gossip, Lycanthrope], 5);
        let t1 = g.player(GenericTown);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.gossip(gossip, |_| true);
        }).unwrap();
        // Lycanthrope kills t1 -> only t1 can die tonight, so Gossip kill is blocked!
        g.night(|n| {
            n.point(lycan, t1);
        }).unwrap();
        g.assert_dead(t1);
        let four_alive = g.living_count().is(4);
        g.assert_true(&four_alive);
    }

    #[test]
    fn gossip_about_superposition_state() {
        use crate::analysis::Analysis;
        use crate::game::Game;
        use crate::script::Script;

        // 5 players: Demon, Minion, Gossip, P4 in [Fool, GenericTown], P5 = GenericTown.
        // Executing P4 puts living_count into a {4, 5} superposition.
        let script = Script::new(&[Gossip, Fool, GenericTown, GenericMinion, GenericDemon]);
        let mut b = Game::builder(script);
        let _demon = b.demon("Demon", []);
        let _minion = b.minion("Minion");
        let gossip = b.good("Gossip");
        let p4 = b.good("P4");
        let p5 = b.good("P5");
        let mut g = b.build();
        g.set_character(gossip, Gossip);
        g.set_character(p5, GenericTown);

        g.night_internal(|_| {}).unwrap();
        // Day 1: execute P4 -> living_count is 5 if P4 is Fool, 4 if P4 is GenericTown.
        g.day_internal(|d| {
            d.execute(p4);
        })
        .unwrap();
        g.night_internal(|_| {}).unwrap();

        // Day 2: Gossip states "4 players are alive".
        g.day_internal(|d| {
            d.gossip(gossip, |g| g.living_count().is(4));
        })
        .unwrap();
        // Night 3: Gossip kills only in worlds where living_count was 4 -> living_count becomes 3
        // (if P4 wasn't Fool) or stays 5 (if P4 was Fool); living_count == 4 is impossible!
        g.night_internal(|_| {}).unwrap();

        let living = g.living_count();
        let living_counts = Analysis::possible_values(&mut g, &living);
        assert!(living_counts.contains(&3));
        assert!(living_counts.contains(&5));
        assert!(!living_counts.contains(&4));

        // Assuming 3 players are alive forces P4 to NOT be Fool (P4 died on Day 1).
        let three_alive = g.living_count().is(3);
        let under_three = Analysis::under(&mut g, &[&three_alive]).unwrap();
        assert_eq!(under_three.player(p4).possible_characters, vec![GenericTown]);

        // Assuming 5 players are alive forces P4 to BE Fool (survived Day 1, gossip was false).
        let five_alive = g.living_count().is(5);
        let under_five = Analysis::under(&mut g, &[&five_alive]).unwrap();
        assert_eq!(under_five.player(p4).possible_characters, vec![Fool]);
    }
}
