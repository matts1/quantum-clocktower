use quantum::characters::Character::*;
use quantum::game::{Game, InconsistentError};

fn main() -> Result<(), InconsistentError> {
    let mut b = Game::builder(scripts::quantum_tips());
    let alice = b.good("Alice");
    let bob = b.good("Bob");
    let carol = b.good("Carol");
    let dave = b.minion("Dave");
    let eve = b.good("Eve");
    let frank = b.good("Frank");
    let grace = b.demon("Grace", [Undertaker, Ravenkeeper, Gossip]);
    let heidi = b.good("Heidi");
    let ivan = b.good("Ivan");
    let judy = b.good("Judy");
    let karl = b.good("Karl");
    let liam = b.minion("Liam");
    let mut game = b.build();

    game.night(|n| {
        // Reminder: If the minions see the damsel, you need to write the following for *all* minions
        n.learn_character(dave, Damsel);
        n.learn_character(liam, Damsel);

    })?;

    // Add this when starting a new day.
    // game.day(|d| {})?;

    // Add this when starting a new night.
    // game.night(|n| {})?;

    Ok(())
}
