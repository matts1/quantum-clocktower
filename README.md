# Quantum Clocktower

A SAT-backed (CaDiCaL) Storyteller engine for **Quantum Blood on the Clocktower**, where players start in a superposition of characters and roles/life statuses narrow as observable Night and Day events occur.

See [`character_reference.md`](character_reference.md) for the script and custom Quantum rule clarifications.

## Prerequisites

- Rust toolchain (`cargo`, edition 2021)
- A C++ compiler (required to build `rustsat-cadical`)

## How to run

The app is driven by editing a Rust file (`games/src/bin/<name>.rs`) and re-running `cargo game <name>` after each thing that needs checking.

To run the included example ([`games/src/bin/example.rs`](games/src/bin/example.rs)):

```sh
cargo game example
```

Each `game.night(...)` and `game.day(...)` call checks consistency, narrows every player's possible characters and life status (`Alive`, `💀` Dead, `❓` Unknown), and prints the summary table.

### Starting a game
Copy copy [`games/src/bin/template.rs`](games/src/bin/template.rs) to a new file in that same directory.
Then run `cargo game <name>`, decide the starting demon and their bluffs, and enter it in to the game.

### Running a night
Collect all player requests into a `game.night(|n| ...)` block, then rerun the code.

Available night events:
- `n.point(actor, target)` — player woke to point at a target
- `n.learn_number(actor, value)` — player woke and learned a number
- `n.learn_character(actor, ch)` — player woke and learned a character (also used on Night 1 to notify Minions of `Damsel`)
- `n.gamble(actor, target, guess)` — player woke to gamble
- `n.barber_swap(demon, p1, p2)` — Demon performed a Barber swap

If the world is illegal, you will get given an `InconsistentError` and need to potentially tell players that their requests are rejected and try again.

Note: I haven't yet implemented a way to work out which players are the cause of the inconsistencies.

Note: When there's only one world (eg. you must wake and recieve a 1), this app does not tell you to inform the player of that. You'll still need to do that yourself.

### Running a day
This works similarly to running a night, except you run a day incrementally in a `game.day(|d| ...)` block. When a player makes a puzzle-guess or damsel guess, you just record it in the day action and re-run. If it is inconsistent, you can ask them again.

Then later in the day, track all gossips and the execution.

Available day events:
- `d.execute(target)` — player was executed
- `d.gossip(speaker, |g| ...)` — public Gossip statement returning a `bool` or symbolic `Bool`
  - If the player gossips something like "Bob is alive in the current superposition", write `d.gossip(speaker, |g| g.player(bob).is_alive())`. For statements with a known concrete truth value, write `|_| true` or `|_| false`.
- `d.mad(player, role)` — player was mad as `role` today (for Pixie)
- `d.damsel_guess(guesser, target)` — public Damsel guess
- `d.puzzle_guess(guesser, guessed_drunk, learned_demon)` — Puzzlemaster guess and learned Demon

### Digging deeper
Drop a temporary `game.inspect("label", |a| ...)` call at the end of `main()` to inspect the superposition with some assumptions. Prints the superposition that would happen with those assumptions and a sample grim (with reminder tokens such as `Poisoned`, `Active`, `Used`) without mutating the game state. Remove or comment it out once done:

```rust
game.inspect("Alice is Drunk", |a| {
    a.character(alice, Drunk);
});
```

Available assumption helpers on `a`: `character`, `not_character`, `alive`, `dead`, `droisoned`, `healthy`, `in_play`, `not_in_play`, `require`.

### End of game
Each night or day commits the resulting state (`Ongoing`, otherwise `Evil` victory, otherwise `Good` victory) and outputs `Ongoing` if the game is still ongoing, or `Game Over — $TEAM wins!`.

### App-specific notes
- **Damsel on Night 1**: Record `n.learn_character(minion, Damsel)` for every Minion if Damsel is in play; leaving it out forces Damsel out of play.
- **Multiple wakes per player**: If a player acts twice in one night (e.g. Ravenkeeper pointing + learning a character, or a Monk who gets Barber-swapped into Lleech), record their actions in night order.
- **Pixie madness**: Record `d.mad(player, role)` on any day a player was mad as `role`; madness clears at the start of the next day.
- **Puzzlemaster guesses**: `d.puzzle_guess(guesser, guessed_drunk, learned_demon)` takes the player you tell the guesser; use `game.inspect` or test candidate `learned_demon` values with `cargo game <name>` to verify what's legal.

## Tests & Linting

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

## Workspace Layout

- `quantum/` — Core SAT-backed game engine and character implementations
- `scripts/` — Script definitions (e.g. `scripts::quantum_tips()`)
- `games/` — Storyteller game binaries (`games/src/bin/*.rs`)
