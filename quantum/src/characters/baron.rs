use crate::characters::{CharacterBehavior, CharacterType};

/// Baron: There are extra Outsiders in play. [+2 Outsiders]
pub struct Baron;

impl CharacterBehavior for Baron {
    const TYPE: CharacterType = CharacterType::Minion;
    const EXTRA_OUTSIDERS: usize = 2;
}

#[cfg(test)]
mod tests {
    use crate::characters::Character::*;
    use crate::testutil::TestGame;

    #[test]
    fn baron_adds_two_outsiders_in_seven_player_game() {
        // 7 players -> base 0 Outsiders; +2 Outsiders with Baron in play.
        let (mut g, _) = TestGame::new([Baron], 7);
        let outsiders = g.count_players(|p| g.game.player(p).is_outsider());
        g.assert_true(&outsiders.is(2));
    }

    #[test]
    fn without_baron_seven_player_game_has_zero_outsiders() {
        let (mut g, _) = TestGame::new([], 7);
        let outsiders = g.count_players(|p| g.game.player(p).is_outsider());
        g.assert_true(&outsiders.is(0));
    }
}
