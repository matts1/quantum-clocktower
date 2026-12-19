use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::reminder::Reminder;
use crate::sat::Bool;

/// Mastermind: If the Demon dies by execution (ending the game), play for 1 more day.
/// If a player is then executed, their team loses.
pub struct Mastermind;

impl CharacterBehavior for Mastermind {
    const TYPE: CharacterType = CharacterType::Minion;

    fn day(game: &mut Game, day: &Day) {
        if let Some(victim) = day.executed() {
            game.when(game.mastermind_active() & !game.is_game_over(), |g| {
                let good = g.player(victim).is_good();
                g.when(good.clone(), |g| g.evil_wins());
                g.when(!good, |g| g.good_wins());
            });
        }
        game.clear_token(Ability::Mastermind, Reminder::Active);
    }

    fn on_player_died(game: &mut Game, victim: PlayerId, source: KillSource) {
        if source != KillSource::Execution {
            return;
        }
        let was_demon = game.player(victim).is_demon();
        let any_demon_alive =
            game.any_player(|q| game.player(q).is_alive() & game.player(q).is_demon());
        game.when(was_demon & !any_demon_alive, Game::activate_mastermind);
    }
}

impl Game {
    /// Activates any working Mastermind for one extra day (called when the Demon or Lleech host
    /// dies by execution), returning true in worlds where a working Mastermind activated.
    pub fn activate_mastermind(&mut self) -> Bool {
        let mut activated = Bool::FALSE;
        for m in self.player_ids() {
            activated = activated
                | self.use_ability(m, Ability::Mastermind, |g, succeeded| {
                    g.when(succeeded.clone(), |g| {
                        g.place_token(m, Ability::Mastermind, Reminder::Active);
                    });
                    g.when(!&succeeded, |g| g.mark_abnormal(m));
                    succeeded
                });
        }
        activated
    }

    /// True if a working Mastermind is currently extending the game for an extra day.
    pub fn mastermind_active(&self) -> Bool {
        self.any_player(|m| {
            self.works(m, Ability::Mastermind)
                & self.player(m).has_token(Ability::Mastermind, Reminder::Active)
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::alignment::Alignment;
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    fn after_demon_executed_with_mastermind() -> TestGame {
        let (mut g, [_mm]) = TestGame::new([Mastermind], 5);
        let demon = g.player(GenericDemon);
        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        g.assert_dead(demon);
        g.assert_ongoing();
        g.night(|_| {}).unwrap();
        g
    }

    #[test]
    fn mastermind_executing_good_player_next_day_wins_for_evil() {
        let mut g = after_demon_executed_with_mastermind();
        let t1 = g.player(GenericTown);
        g.day(|d| {
            d.execute(t1);
        }).unwrap();
        g.assert_wins(Alignment::Evil);
    }

    #[test]
    fn mastermind_executing_evil_player_next_day_wins_for_good() {
        let mut g = after_demon_executed_with_mastermind();
        let mm = g.player(Mastermind);
        g.day(|d| {
            d.execute(mm);
        }).unwrap();
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn mastermind_no_execution_next_day_wins_for_good() {
        let mut g = after_demon_executed_with_mastermind();
        g.day(|_| {}).unwrap();
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn mastermind_does_not_trigger_when_demon_dies_at_night() {
        let (mut g, [_mm]) = TestGame::new([Mastermind], 5);
        let demon = g.player(GenericDemon);
        g.night(|n| {
            n.point(demon, demon);
        }).unwrap();
        g.assert_dead(demon);
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn mastermind_extends_even_when_only_two_players_remain_alive() {
        let (mut g, [_mm]) = TestGame::new([Mastermind], 5);
        let demon = g.player(GenericDemon);
        let [t1, t2, _t3] = g.players(GenericTown);

        g.night(|n| {
            n.point(demon, t1);
        }).unwrap();
        g.day(|d| {
            d.execute(t2);
        }).unwrap(); // 3 alive: mm, demon, t3
        g.night(|_| {}).unwrap();
        // Execute Demon -> 2 alive (mm, t3), but Mastermind keeps game ongoing for 1 more day!
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        g.assert_ongoing();

        g.night(|_| {}).unwrap();
        g.day(|_| {}).unwrap(); // No execution -> Good wins (not Evil from 2 alive)!
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn mastermind_triggers_even_if_executed_player_survives() {
        let (mut g, [_mm, fool]) = TestGame::new([Mastermind, Fool], 5);
        let demon = g.player(GenericDemon);

        g.night(|_| {}).unwrap();
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        g.assert_ongoing();
        g.night(|_| {}).unwrap();
        // Fool survives execution, but a Good player was executed -> Evil wins!
        g.day(|d| {
            d.execute(fool);
        }).unwrap();
        g.assert_alive(fool);
        g.assert_wins(Alignment::Evil);
    }

    #[test]
    fn poisoned_mastermind_does_not_extend_game() {
        let (mut g, [mm, poisoner]) = TestGame::new([Mastermind, Poisoner], 10);
        let demon = g.player(GenericDemon);

        g.night(|n| {
            n.point(poisoner, mm);
        }).unwrap();
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        g.assert_dead(demon);
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn dead_mastermind_does_not_extend_game() {
        let (mut g, [mm]) = TestGame::new([Mastermind], 5);
        let demon = g.player(GenericDemon);

        g.night(|n| {
            n.point(demon, mm);
        }).unwrap();
        g.assert_dead(mm);
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        g.assert_wins(Alignment::Good);
    }

    #[test]
    fn poisoned_mastermind_on_extra_night_wins_for_good() {
        let (mut g, [mm, poisoner]) = TestGame::new([Mastermind, Poisoner], 10);
        let demon = g.player(GenericDemon);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(poisoner, t1);
        }).unwrap();
        g.day(|d| {
            d.execute(demon);
        }).unwrap();
        g.assert_ongoing();

        // Extra night: Poisoner poisons Mastermind -> game immediately ends for Good.
        g.night(|n| {
            n.point(poisoner, mm);
        }).unwrap();
        g.assert_wins(Alignment::Good);
    }
}
