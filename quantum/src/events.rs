use crate::characters::{Ability, Character};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::{Bool, Sym};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KillSource {
    Demon,
    Execution,
    Gamble,
    Lycanthrope,
    Gossip,
    LleechHost,
}

#[derive(Clone, Copy, Debug)]
enum NightAction {
    Point(PlayerId),
    Number(usize),
    Character(Character),
    Gamble(PlayerId, Character),
    BarberSwap(PlayerId, PlayerId),
}

#[derive(Clone, Debug)]
struct RecordedAction {
    action: NightAction,
    explained: Bool,
}

/// Publicly observable events during a single Night phase, keyed by actor,
/// along with wake accounting ensuring every observed action is explained by a waking ability.
#[derive(Clone, Debug, Default)]
pub struct Night {
    actions: BTreeMap<PlayerId, Vec<RecordedAction>>,
}

fn take_actions<T: Copy>(
    entries: &mut [RecordedAction],
    path_cond: &Bool,
    mut extract: impl FnMut(NightAction) -> Option<T>,
) -> (Vec<(Bool, T)>, Bool) {
    let mut matched = Vec::new();
    let mut remaining = Bool::TRUE;
    for entry in entries {
        let Some(val) = extract(entry.action) else {
            continue;
        };
        let prev_explained = entry.explained.clone();
        let take = &remaining & !&prev_explained;
        let pc_take = path_cond & &take;
        if !pc_take.is_const_false() {
            entry.explained = &prev_explained | &pc_take;
            matched.push((take, val));
        }
        remaining = remaining & prev_explained;
        if remaining.is_const_false() {
            break;
        }
    }
    (matched, remaining)
}

impl Night {
    fn record(&mut self, actor: PlayerId, action: NightAction) -> &mut Self {
        self.actions.entry(actor).or_default().push(RecordedAction {
            action,
            explained: Bool::FALSE,
        });
        self
    }

    /// Records that `actor` woke and pointed at `target`.
    pub fn point(&mut self, actor: PlayerId, target: PlayerId) -> &mut Self {
        self.record(actor, NightAction::Point(target))
    }

    /// Records that `demon` performed a Barber swap between `p1` and `p2`.
    pub fn barber_swap(&mut self, demon: PlayerId, p1: PlayerId, p2: PlayerId) -> &mut Self {
        assert!(
            !self
                .actions
                .values()
                .flatten()
                .any(|e| matches!(e.action, NightAction::BarberSwap(_, _))),
            "At most one barber_swap per night"
        );
        self.record(demon, NightAction::BarberSwap(p1, p2))
    }

    /// Records that `actor` woke and learned the number `value`.
    pub fn learn_number(&mut self, actor: PlayerId, value: usize) -> &mut Self {
        self.record(actor, NightAction::Number(value))
    }

    /// Records that `actor` woke and learned character `ch`.
    pub fn learn_character(&mut self, actor: PlayerId, ch: Character) -> &mut Self {
        self.record(actor, NightAction::Character(ch))
    }

    /// Records that `actor` woke and gambled that `target` is `guess`.
    pub fn gamble(&mut self, actor: PlayerId, target: PlayerId, guess: Character) -> &mut Self {
        self.record(actor, NightAction::Gamble(target, guess))
    }

    /// Enforces that every player who took an observable action tonight woke for a matching step.
    pub fn finish(self, game: &mut Game) {
        for entry in self.actions.into_values().flatten() {
            game.require(entry.explained);
        }
    }
}

impl Game {
    fn consume_night_event<T: Copy>(
        &mut self,
        actor: PlayerId,
        required: bool,
        extract: impl FnMut(NightAction) -> Option<T>,
        mut on_event: impl FnMut(&mut Self, T),
    ) {
        let mut night = self
            .current_night
            .take()
            .expect("night event helper called outside Game::night");
        let (matched, remaining) = match night.actions.get_mut(&actor) {
            Some(entries) => take_actions(entries, &self.path_cond, extract),
            None => (Vec::new(), Bool::TRUE),
        };
        self.current_night = Some(night);
        for (take, val) in matched {
            self.when(take, |g| on_event(g, val));
        }
        if required {
            self.forbid(remaining);
        }
    }

    /// Records that `actor` woke to point under `self.path_cond`, running `on_point` with their
    /// target if they pointed tonight or forbidding `self.path_cond` if they did not.
    pub fn expect_point(&mut self, actor: PlayerId, on_point: impl FnMut(&mut Self, PlayerId)) {
        self.consume_night_event(
            actor,
            true,
            |a| match a {
                NightAction::Point(target) => Some(target),
                _ => None,
            },
            on_point,
        );
    }

    /// Like `expect_point`, except not pointing tonight is allowed.
    pub fn maybe_point(&mut self, actor: PlayerId, on_point: impl FnMut(&mut Self, PlayerId)) {
        self.consume_night_event(
            actor,
            false,
            |a| match a {
                NightAction::Point(target) => Some(target),
                _ => None,
            },
            on_point,
        );
    }

    /// Runs `on_swap` with `(p1, p2)` if `actor` performed a Barber swap tonight,
    /// marking the swap as explained under `self.path_cond`.
    pub fn maybe_barber_swap(
        &mut self,
        actor: PlayerId,
        mut on_swap: impl FnMut(&mut Self, PlayerId, PlayerId),
    ) {
        self.consume_night_event(
            actor,
            false,
            |a| match a {
                NightAction::BarberSwap(p1, p2) => Some((p1, p2)),
                _ => None,
            },
            |g, (p1, p2)| on_swap(g, p1, p2),
        );
    }

    /// Records that `actor` woke to receive a number under `self.path_cond`. If `actor` did not
    /// learn a number tonight, forbids `self.path_cond`; otherwise enforces `truth` (subject to
    /// Vortox inversion) in worlds where `accurate` holds.
    pub fn expect_number(
        &mut self,
        actor: PlayerId,
        ability: Ability,
        accurate: &Bool,
        mut truth: impl FnMut(&Self) -> Sym<usize>,
    ) {
        self.consume_night_event(
            actor,
            true,
            |a| match a {
                NightAction::Number(val) => Some(val),
                _ => None,
            },
            |g, learned| {
                g.require_info_eq(actor, ability, accurate, learned, |g| truth(g));
            },
        );
    }

    /// Records that `actor` woke to receive a character under `self.path_cond`. If `actor` did
    /// not learn a character tonight, forbids `self.path_cond`; otherwise enforces `truth`
    /// (subject to Vortox inversion) in worlds where `accurate` holds and returns the learned
    /// character symbolically.
    pub fn expect_character(
        &mut self,
        actor: PlayerId,
        ability: Ability,
        accurate: &Bool,
        mut truth: impl FnMut(&Self) -> Sym<Character>,
    ) -> Sym<Character> {
        let mut choices = Vec::new();
        self.consume_night_event(
            actor,
            true,
            |a| match a {
                NightAction::Character(ch) => Some(ch),
                _ => None,
            },
            |g, learned| {
                choices.push((learned, g.path_cond.clone()));
                g.require_info_eq(actor, ability, accurate, learned, |g| truth(g));
            },
        );
        Sym::from_choices(choices)
    }

    /// Records that `actor` woke to gamble under `self.path_cond`, running `on_gamble` with
    /// `(target, guess)` if they gambled tonight or forbidding `self.path_cond` if they did not.
    pub fn expect_gamble(
        &mut self,
        actor: PlayerId,
        mut on_gamble: impl FnMut(&mut Self, PlayerId, Character),
    ) {
        self.consume_night_event(
            actor,
            true,
            |a| match a {
                NightAction::Gamble(target, guess) => Some((target, guess)),
                _ => None,
            },
            |g, (target, guess)| on_gamble(g, target, guess),
        );
    }
}

/// Symbolic Gossip predicate evaluated against `&Game` during [`Gossip::day`](crate::characters::gossip::Gossip).
pub type GossipFn<'a> = Box<dyn Fn(&Game) -> Bool + 'a>;

/// Publicly observable events during a single Day phase.
#[derive(Default)]
pub struct Day<'a> {
    executed: Option<PlayerId>,
    damsel_guesses: Vec<(PlayerId, PlayerId)>,
    puzzle_guesses: Vec<(PlayerId, PlayerId, PlayerId)>,
    gossips: Vec<(PlayerId, GossipFn<'a>)>,
    madness: Vec<(PlayerId, Character)>,
}

impl<'a> Day<'a> {
    /// Records that `target` was executed today.
    pub fn execute(&mut self, target: PlayerId) -> &mut Self {
        self.executed = Some(target);
        self
    }

    /// Records that `guesser` publicly made a Damsel guess on `target`.
    pub fn damsel_guess(&mut self, guesser: PlayerId, target: PlayerId) -> &mut Self {
        self.damsel_guesses.push((guesser, target));
        self
    }

    /// Records that `guesser` made a Puzzlemaster guess that `guessed_drunk` is the puzzle-drunk
    /// and learned `learned_demon`.
    pub fn puzzle_guess(
        &mut self,
        guesser: PlayerId,
        guessed_drunk: PlayerId,
        learned_demon: PlayerId,
    ) -> &mut Self {
        self.puzzle_guesses
            .push((guesser, guessed_drunk, learned_demon));
        self
    }

    /// Records that `speaker` made a public Gossip statement whose truth value is computed by
    /// `statement` (returning either a concrete `bool` or a symbolic [`Bool`]).
    pub fn gossip<R: Into<Bool>>(
        &mut self,
        speaker: PlayerId,
        statement: impl Fn(&Game) -> R + 'a,
    ) -> &mut Self {
        self.gossips
            .push((speaker, Box::new(move |g| statement(g).into())));
        self
    }

    /// Records that `player` was mad as `role` today (for Pixie).
    pub fn mad(&mut self, player: PlayerId, role: Character) -> &mut Self {
        self.madness.push((player, role));
        self
    }

    /// Returns the player executed today, if any.
    pub fn executed(&self) -> Option<PlayerId> {
        self.executed
    }

    /// Returns all `(guesser, target)` Damsel guesses made today.
    pub fn damsel_guesses(&self) -> &[(PlayerId, PlayerId)] {
        &self.damsel_guesses
    }

    /// Returns all `(guesser, guessed_drunk, learned_demon)` Puzzlemaster guesses made today.
    pub fn puzzle_guesses(&self) -> &[(PlayerId, PlayerId, PlayerId)] {
        &self.puzzle_guesses
    }

    /// Returns all `(speaker, statement)` Gossip statements made today.
    pub fn gossips(&self) -> &[(PlayerId, GossipFn<'a>)] {
        &self.gossips
    }

    /// Returns all `(player, role)` madness declarations made today.
    pub fn madness(&self) -> &[(PlayerId, Character)] {
        &self.madness
    }
}
