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

    // --- Night 1 ---
    game.night(|n| {
        // Damsel in play: both Minions learn Damsel.
        n.learn_character(dave, Damsel);
        n.learn_character(liam, Damsel);
        // Active Evil points (Dave: Poisoner/DA, Grace: Pukka/Lleech).
        n.point(dave, alice);
        n.point(grace, alice);
        // Good Night 1 info wakes.
        n.learn_number(alice, 1);
        n.learn_character(bob, Monk);
        n.learn_number(eve, 1);
        n.learn_number(judy, 3);
    })?;

    // --- Day 1 ---
    game.day(|d| {
        d.gossip(carol, |_| true);
        d.gossip(frank, |_| true);
        // Gossip about the current superposition
        d.gossip(heidi, |g| g.player(dave).is_alive());
        d.gossip(ivan, |_| true);
        d.gossip(karl, |_| true);
        d.execute(bob);
    })?;

    // --- Night 2 ---
    game.night(|n| {
        n.point(dave, carol);
        n.point(frank, alice);
        n.gamble(karl, bob, Monk);
        n.point(grace, alice);
        n.learn_number(eve, 1);
        n.learn_number(judy, 1);
    })?;

    // Execute the demon. They are in a superposition of alive and dead
    game.day(|d| {
        d.execute(grace);
    })?;

    game.inspect("Alice is Drunk", |assume| {
        assume.character(alice, Drunk);
    });
    game.inspect("Grace is Lleech & Karl is dead", |assume| {
        assume.character(grace, Lleech);
        assume.dead(karl);
    });
    game.inspect("Demon is dead", |assume| {
        assume.dead(grace);
    });

    // Demon chooses not to wake. They must be dead. It must be a mastermind day.
    game.night(|n| {
        n.point(dave, carol);
        n.point(frank, alice);
        n.learn_number(eve, 1);
        n.learn_number(judy, 1);
    })?;

    // Don't execute anyone. Good wins!
    game.day(|_| {
    })?;

    Ok(())
}
