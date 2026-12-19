use crate::alignment::Alignment;
use crate::analysis::Analysis;
use crate::characters::{Ability, Character};
use crate::events::{Day, KillSource, Night};
use crate::player::{Player, PlayerId, StartingRole};
use crate::reminder::{Reminder, TokenValue};
use crate::sat::{Bool, Solver, Sym};
use crate::script::Script;
use crate::world::World;
use std::fmt;
use std::time::{Duration, Instant};

/// Outcome of resolving win conditions at the end of a Night or Day phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameStatus {
    /// At least one consistent world remains where neither team has won.
    Ongoing,
    /// No ongoing worlds remain; the game has ended with a victory for the given team.
    GameOver(Alignment),
}

impl fmt::Display for GameStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Ongoing => write!(f, "Ongoing"),
            Self::GameOver(team) => write!(f, "Game Over — {team} wins!"),
        }
    }
}

/// Narrowed analysis and win-condition outcome returned by `Game::night` and `Game::day`.
#[derive(Clone, Debug)]
pub struct PhaseOutcome {
    pub status: GameStatus,
    pub analysis: Analysis,
}

/// Error returned by `Game::night` or `Game::day` when the resulting game state has no
/// consistent world (UNSAT).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InconsistentError {
    pub phase: String,
}

impl fmt::Display for InconsistentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: game state is inconsistent (UNSAT)", self.phase)
    }
}

impl std::error::Error for InconsistentError {}

/// Builder for constructing a [`Game`] by adding seated players in order.
pub struct GameBuilder {
    script: Script,
    players: Vec<(String, StartingRole)>,
}

impl GameBuilder {
    fn add(&mut self, name: impl Into<String>, role: StartingRole) -> PlayerId {
        let id = PlayerId::from_index(self.players.len());
        self.players.push((name.into(), role));
        id
    }

    /// Adds a Good player in the next seat and returns their `PlayerId`.
    pub fn good(&mut self, name: impl Into<String>) -> PlayerId {
        self.add(name, StartingRole::Good)
    }

    /// Adds a Minion player in the next seat and returns their `PlayerId`.
    pub fn minion(&mut self, name: impl Into<String>) -> PlayerId {
        self.add(name, StartingRole::Minion)
    }

    /// Adds the Demon player with `bluffs` in the next seat and returns their `PlayerId`.
    pub fn demon(
        &mut self,
        name: impl Into<String>,
        bluffs: impl IntoIterator<Item = Character>,
    ) -> PlayerId {
        self.add(
            name,
            StartingRole::Demon {
                bluffs: bluffs.into_iter().collect(),
            },
        )
    }

    /// Finalizes setup and creates the [`Game`].
    pub fn build(self) -> Game {
        let setup: Vec<(&str, StartingRole)> = self
            .players
            .iter()
            .map(|(name, role)| (name.as_str(), role.clone()))
            .collect();
        Game::new(self.script, &setup)
    }
}

/// Builder passed to [`Game::inspect`] for stating temporary assumptions to query under.
pub struct Assumptions<'a> {
    game: &'a Game,
    conds: Vec<Bool>,
}

impl<'a> Assumptions<'a> {
    /// Assumes `player` currently holds character `ch`.
    pub fn character(&mut self, player: PlayerId, ch: Character) -> &mut Self {
        self.conds.push(self.game.player(player).character.is(ch));
        self
    }

    /// Assumes `player` does not currently hold character `ch`.
    pub fn not_character(&mut self, player: PlayerId, ch: Character) -> &mut Self {
        self.conds.push(!self.game.player(player).character.is(ch));
        self
    }

    /// Assumes `player` is currently alive.
    pub fn alive(&mut self, player: PlayerId) -> &mut Self {
        self.conds.push(self.game.player(player).is_alive());
        self
    }

    /// Assumes `player` is currently dead.
    pub fn dead(&mut self, player: PlayerId) -> &mut Self {
        self.conds.push(!self.game.player(player).is_alive());
        self
    }

    /// Assumes `player` is currently drunk or poisoned.
    pub fn droisoned(&mut self, player: PlayerId) -> &mut Self {
        self.conds.push(self.game.droisoned(player));
        self
    }

    /// Assumes `player` is currently sober and healthy.
    pub fn healthy(&mut self, player: PlayerId) -> &mut Self {
        self.conds.push(!self.game.droisoned(player));
        self
    }

    /// Assumes `ch` is currently in play on some player.
    pub fn in_play(&mut self, ch: Character) -> &mut Self {
        self.conds.push(self.game.is_in_play(ch));
        self
    }

    /// Assumes `ch` is not currently in play on any player.
    pub fn not_in_play(&mut self, ch: Character) -> &mut Self {
        self.conds.push(!self.game.is_in_play(ch));
        self
    }

    /// Adds an arbitrary symbolic `Bool` assumption.
    pub fn require(&mut self, cond: Bool) -> &mut Self {
        self.conds.push(cond);
        self
    }
}

/// Incremental Quantum Blood on the Clocktower game state backed by CaDiCaL.
pub struct Game {
    pub script: Script,
    pub players: Vec<Player>,
    pub solver: Solver,
    pub path_cond: Bool,
    bluffs: Vec<Character>,
    pending_inits: Vec<(PlayerId, Ability, Bool)>,

    pub night_number: usize,
    pub current_night: Option<Night>,
    pub executed_died_today: Bool,
    pub executed_character_today: Sym<Character>,
    pub recent_executee_evil: Bool,
    pub recent_executee_character: Sym<Character>,
    pub barber_triggered: Bool,

    pub good_wins: Bool,
    pub evil_wins: Bool,
}

impl Game {
    /// Creates a [`GameBuilder`] for seating players one by one in order.
    pub fn builder(script: Script) -> GameBuilder {
        GameBuilder {
            script,
            players: Vec::new(),
        }
    }

    /// Creates a new Quantum Clocktower game with known starting role groups
    /// (`Good`, `Minion`, or `Demon { bluffs }`) and standard BotC setup rules for 5–15 players.
    pub fn new(script: Script, setup_players: &[(&str, StartingRole)]) -> Self {
        let n = setup_players.len();
        assert!((5..=15).contains(&n), "BotC supports 5..=15 players, got {n}");

        let expected_minions = match n {
            5..=9 => 1,
            10..=12 => 2,
            _ => 3,
        };
        let mut bluffs: Vec<Character> = Vec::new();
        let mut demon_count = 0;
        let mut minion_count = 0;
        for (_, role) in setup_players {
            match role {
                StartingRole::Demon { bluffs: b } => {
                    demon_count += 1;
                    bluffs = b.clone();
                }
                StartingRole::Minion => minion_count += 1,
                StartingRole::Good => {}
            }
        }
        assert_eq!(demon_count, 1, "Expected exactly 1 Demon, got {demon_count}");
        assert_eq!(
            minion_count, expected_minions,
            "Expected {expected_minions} Minion(s) for {n} players, got {minion_count}"
        );

        for &b in &bluffs {
            assert!(
                script.all_characters().contains(&b),
                "Bluff {b} is not on the script"
            );
            assert_eq!(
                b.alignment(),
                Alignment::Good,
                "Demon bluff {b} must be a Good character"
            );
        }

        let mut solver = Solver::new();
        let players: Vec<Player> = setup_players
            .iter()
            .enumerate()
            .map(|(i, (name, role))| {
                Player::new(
                    &mut solver,
                    PlayerId::from_index(i),
                    (*name).to_string(),
                    role,
                    &script,
                    &bluffs,
                )
            })
            .collect();

        let mut game = Self {
            script,
            players,
            solver,
            path_cond: Bool::TRUE,
            bluffs,
            pending_inits: Vec::new(),
            night_number: 0,
            current_night: None,
            executed_died_today: Bool::FALSE,
            executed_character_today: Sym::empty(),
            recent_executee_evil: Bool::FALSE,
            recent_executee_character: Sym::empty(),
            barber_triggered: Bool::FALSE,
            good_wins: Bool::FALSE,
            evil_wins: Bool::FALSE,
        };

        game.enforce_setup_rules();
        game
    }

    fn enforce_setup_rules(&mut self) {
        let n = self.players.len();
        let all_chars = self.script.all_characters().to_vec();

        // Each unique character on the script appears in play at most once.
        for &ch in &all_chars {
            if !ch.is_unique() {
                continue;
            }
            let holders: Vec<Bool> = self
                .player_ids()
                .map(|p| self.player(p).character.is(ch))
                .collect();
            self.solver.assert_at_most_one(&holders);
        }

        // Standard Blood on the Clocktower Outsider count (+ Baron modifier if applicable).
        let base_outsiders = match n {
            5 => 0,
            6 => 1,
            _ => (n - 1) % 3,
        };
        let outsider_count = self.count_players(|p| self.player(p).is_outsider());
        let modifiers: Vec<(Bool, usize)> = all_chars
            .iter()
            .filter_map(|&ch| {
                let extra = ch.extra_outsiders();
                (extra > 0).then(|| (self.is_in_play(ch), extra))
            })
            .collect();
        let expected_outsiders =
            Self::expected_outsiders_constraint(&outsider_count, base_outsiders, &modifiers);
        self.require(expected_outsiders);
    }

    fn expected_outsiders_constraint(
        outsider_count: &Sym<usize>,
        base: usize,
        modifiers: &[(Bool, usize)],
    ) -> Bool {
        match modifiers {
            [] => outsider_count.is(base),
            [(cond, delta), rest @ ..] => Bool::ite(
                cond,
                &Self::expected_outsiders_constraint(outsider_count, base + delta, rest),
                &Self::expected_outsiders_constraint(outsider_count, base, rest),
            ),
        }
    }

    /// Looks up a player's `PlayerId` by name (case-insensitive), panicking if unknown.
    pub fn player_id(&self, name: &str) -> PlayerId {
        self.players
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case(name))
            .map(|p| p.id)
            .unwrap_or_else(|| panic!("Unknown player: {name}"))
    }

    /// Returns a shared reference to the player at seat `id`.
    pub fn player(&self, id: PlayerId) -> &Player {
        &self.players[id.index()]
    }

    /// Returns a mutable reference to the player at seat `id`.
    pub fn player_mut(&mut self, id: PlayerId) -> &mut Player {
        &mut self.players[id.index()]
    }

    /// Returns the total number of players seated in the game.
    pub fn num_players(&self) -> usize {
        self.players.len()
    }

    /// Iterates over every `PlayerId` in clockwise seat order.
    pub fn player_ids(&self) -> impl Iterator<Item = PlayerId> {
        (0..self.players.len()).map(PlayerId::from_index)
    }

    /// Constrains player `p` to hold character `ch`.
    pub fn set_character(&mut self, p: PlayerId, ch: Character) {
        self.require(self.player(p).character.is(ch));
    }

    /// Returns a symbolic `Bool` that is true in worlds where some player holds character `ch`.
    pub fn is_in_play(&self, ch: Character) -> Bool {
        self.any_player(|p| self.player(p).character.is(ch))
    }

    /// Constrains whether character `ch` is in play on some player (e.g. Minion Damsel info).
    pub fn set_in_play(&mut self, ch: Character, in_play: bool) {
        let present = self.is_in_play(ch);
        self.require(if in_play { present } else { !present });
    }

    /// Returns `true` while inside `Game::night`.
    pub fn is_night(&self) -> bool {
        self.current_night.is_some()
    }

    /// Returns `true` during Night 1.
    pub fn is_first_night(&self) -> bool {
        self.night_number == 1
    }

    /// Executes `f` under an extended symbolic path condition (`path_cond & cond`),
    /// returning `R::default()` without calling `f` if the combined condition folds to false.
    pub fn when<R: Default>(&mut self, cond: Bool, f: impl FnOnce(&mut Self) -> R) -> R {
        let prev = self.path_cond.clone();
        let next = &prev & &cond;
        if next.is_const_false() {
            return R::default();
        }
        self.path_cond = next;
        let out = f(self);
        self.path_cond = prev;
        out
    }

    /// Asserts that `cond` must hold whenever the current path condition is true.
    pub fn require(&mut self, cond: Bool) {
        let guarded = self.path_cond.implies(&cond);
        self.solver.assert_true(&guarded);
    }

    /// Asserts that `cond` must be false whenever the current path condition is true.
    pub fn forbid(&mut self, cond: Bool) {
        self.require(!cond);
    }

    /// Allocates a symbolic choice from `domain` that is assigned iff `self.path_cond` holds.
    pub fn fresh_choice<T: Copy + Eq>(&mut self, domain: &[T]) -> Sym<T> {
        Sym::fresh_optional(&mut self.solver, domain, &self.path_cond)
    }

    /// Storyteller optionally chooses at most one value from `domain` under `self.path_cond`.
    pub fn storyteller_maybe_choose<T: Copy + Eq>(&mut self, domain: &[T]) -> Sym<T> {
        if self.path_cond.is_const_false() {
            return Sym::empty();
        }
        let vars: Vec<Bool> = (0..domain.len()).map(|_| self.solver.fresh_var()).collect();
        self.solver.assert_at_most_one(&vars);
        for v in &vars {
            self.solver.assert_true(&v.implies(&self.path_cond));
        }
        Sym::from_choices(domain.iter().copied().zip(vars).collect())
    }

    /// Places a flag reminder `token` on whichever layer of `p` holds `ab` under `path_cond`.
    pub fn place_token(&mut self, p: PlayerId, ab: Ability, token: Reminder) {
        let pc = self.path_cond.clone();
        self.player_mut(p)
            .set_token(ab, token, &pc, TokenValue::Flag(Bool::TRUE));
    }

    /// Places a `PlayerId`-valued `token` on whichever layer of `p` holds `ab` under `path_cond`.
    pub fn place_player_token(
        &mut self,
        p: PlayerId,
        ab: Ability,
        token: Reminder,
        target: &Sym<PlayerId>,
    ) {
        let pc = self.path_cond.clone();
        self.player_mut(p)
            .set_token(ab, token, &pc, TokenValue::Player(target.clone()));
    }

    /// Places a `Character`-valued `token` on whichever layer of `p` holds `ab` under `path_cond`.
    pub fn place_character_token(
        &mut self,
        p: PlayerId,
        ab: Ability,
        token: Reminder,
        val: &Sym<Character>,
    ) {
        let pc = self.path_cond.clone();
        self.player_mut(p)
            .set_token(ab, token, &pc, TokenValue::Character(val.clone()));
    }

    /// Removes reminder `token` from whichever layer of `p` holds `ab` under `path_cond`.
    pub fn remove_token(&mut self, p: PlayerId, ab: Ability, token: Reminder) {
        let pc = self.path_cond.clone();
        self.player_mut(p).remove_token(ab, token, &pc);
    }

    /// Removes reminder `token` from `ab` on every player under `path_cond`.
    pub fn clear_token(&mut self, ab: Ability, token: Reminder) {
        let pc = self.path_cond.clone();
        for p in &mut self.players {
            p.remove_token(ab, token, &pc);
        }
    }

    fn trigger_ability_init(&mut self, p: PlayerId, ab: Ability, cond: Bool) {
        let guarded = &self.path_cond & &cond;
        if guarded.is_const_false() {
            return;
        }
        if self.is_night() {
            self.when(cond, |g| ab.on_ability_init(g, p));
        } else {
            self.pending_inits.push((p, ab, guarded));
        }
    }

    fn init_gained_character(&mut self, p: PlayerId, gained: &Sym<Character>) {
        for ch in gained.values() {
            let cond = gained.is(ch)
                & if ch.works_while_dead() {
                    Bool::TRUE
                } else {
                    self.player(p).is_alive()
                };
            self.trigger_ability_init(p, ch.ability(), cond);
        }
    }

    /// Simultaneously swaps the base characters of `p1` and `p2` under `path_cond` (e.g. Barber
    /// swap), replacing both base characters and clearing their tokens/granted layers, then
    /// firing `on_ability_init` on both gained abilities.
    pub fn swap_characters(&mut self, p1: PlayerId, p2: PlayerId) {
        let c1 = self.player(p1).character.clone();
        let c2 = self.player(p2).character.clone();
        let pc = self.path_cond.clone();
        self.player_mut(p1).replace_character(&pc, &c2);
        self.player_mut(p2).replace_character(&pc, &c1);

        self.init_gained_character(p1, &c2);
        self.init_gained_character(p2, &c1);
    }

    /// Replaces `p`'s base character under `path_cond`, resetting layer 0 tokens, revoking
    /// granted layers, and firing `on_ability_init` on the new ability.
    pub fn replace_character(&mut self, p: PlayerId, new_char: &Sym<Character>) {
        let pc = self.path_cond.clone();
        self.player_mut(p).replace_character(&pc, new_char);
        self.init_gained_character(p, new_char);
    }

    /// Grants a real working ability `child` directly above `parent` on `p`'s ability stack
    /// under `path_cond`, firing `on_ability_init` on the newly gained real ability.
    pub fn grant_ability(&mut self, p: PlayerId, parent: Ability, child: &Sym<Ability>) {
        let parent_real = self.player(p).has_ability(parent);
        let pc = self.path_cond.clone();
        self.player_mut(p)
            .grant_ability_from(&pc, parent, child, true);

        let gained: Vec<Ability> = child.values().collect();
        for ab in gained {
            let cond = &parent_real & child.is(ab);
            self.trigger_ability_init(p, ab, cond);
        }
    }

    /// Grants a wake-only illusion `child` (e.g. Drunk's fake Townsfolk) directly above `parent`
    /// on `p`'s ability stack under `path_cond`, without triggering `on_ability_init`.
    pub fn grant_illusion(&mut self, p: PlayerId, parent: Ability, child: &Sym<Ability>) {
        let pc = self.path_cond.clone();
        self.player_mut(p)
            .grant_ability_from(&pc, parent, child, false);
    }

    /// Ends `parent`'s ability grant (and transitively anything stacked above it) on `p`
    /// under `path_cond`.
    pub fn revoke_ability(&mut self, p: PlayerId, parent: Ability) {
        let pc = self.path_cond.clone();
        self.player_mut(p)
            .grant_ability_from(&pc, parent, &Sym::empty(), false);
    }

    /// True if `p` is currently drunk or poisoned by their own ability (e.g. Cannibal eating an
    /// evil executee) rather than another character's ability — skipped by Mathematician.
    pub fn internally_droisoned(&self, p: PlayerId) -> Bool {
        self.cannibal_self_poisoned(p)
    }

    /// Returns whether each player is currently drunk or poisoned, indexed by `PlayerId::index()`.
    ///
    /// Computed via bounded fixed-point propagation over shared `Bool` DAGs (one round per
    /// active droisoning/blocking source type), avoiding recursive `O(N!)` path explosion.
    pub fn droisoned_all(&self) -> Vec<Bool> {
        let intrinsic: Vec<Bool> = self
            .player_ids()
            .map(|p| self.player(p).has_ability(Ability::Drunk) | self.internally_droisoned(p))
            .collect();

        let has_poisoner = self.script.has_character(Character::Poisoner);
        let has_pukka = self.script.has_character(Character::Pukka);
        let has_lleech = self.script.has_character(Character::Lleech);
        let has_demon = has_pukka || has_lleech;
        let has_pm = self.script.has_character(Character::Puzzlemaster);
        let has_monk = has_demon && self.script.has_character(Character::Monk);

        let rounds = usize::from(has_poisoner)
            + usize::from(has_demon)
            + usize::from(has_pm)
            + usize::from(has_pm && self.script.has_character(Character::Cannibal))
            + usize::from(has_monk);

        let mut d = intrinsic.clone();
        for _ in 0..rounds {
            let monk_prot: Vec<Bool> = if has_monk {
                self.player_ids()
                    .map(|p| self.monk_protected_with(p, &d))
                    .collect()
            } else {
                vec![Bool::FALSE; self.players.len()]
            };
            let next: Vec<Bool> = self
                .player_ids()
                .map(|p| {
                    let mut v = intrinsic[p.index()].clone();
                    if has_poisoner {
                        v = v | self.poisoner_poisons(p, &d);
                    }
                    if has_pukka {
                        v = v | self.pukka_poisons(p, &d, &monk_prot);
                    }
                    if has_lleech {
                        v = v | self.lleech_poisons(p, &d, &monk_prot);
                    }
                    if has_pm {
                        v = v | self.puzzlemaster_drunks(p, &d);
                    }
                    v
                })
                .collect();
            if next.iter().zip(&d).all(|(a, b)| a.is_same(b)) {
                return next;
            }
            d = next;
        }
        d
    }

    /// True if `p` is currently drunk or poisoned.
    pub fn droisoned(&self, p: PlayerId) -> Bool {
        self.droisoned_all().swap_remove(p.index())
    }

    /// True if `p` holds real ability `ab` (and is alive unless `ab` works while dead)
    /// and is sober and healthy under the given `droisoned` table.
    pub fn works_with(&self, p: PlayerId, ab: Ability, droisoned: &[Bool]) -> Bool {
        let pl = self.player(p);
        let active = if ab.character().works_while_dead() {
            pl.has_ability(ab)
        } else {
            pl.is_alive() & pl.has_ability(ab)
        };
        active & !&droisoned[p.index()]
    }

    /// True if `p` is alive, holds real ability `ab`, and is sober and healthy.
    pub fn works(&self, p: PlayerId, ab: Ability) -> Bool {
        let pl = self.player(p);
        let active = pl.is_alive() & pl.has_ability(ab);
        if active.is_const_false() {
            return Bool::FALSE;
        }
        active & !self.droisoned(p)
    }

    /// True if abnormal-ability tracking is active (always enabled in unit tests, or whenever
    /// `Mathematician` is on the script).
    pub fn tracks_abnormal(&self) -> bool {
        cfg!(test) || self.script.has_character(Character::Mathematician)
    }

    /// Marks `p` as having an ability malfunction since dawn under `path_cond` (for Mathematician),
    /// skipping worlds where `p` is internally droisoned (e.g. Cannibal self-poisoning).
    pub fn mark_abnormal(&mut self, p: PlayerId) {
        if !self.tracks_abnormal() {
            return;
        }
        let pc = &self.path_cond & !self.internally_droisoned(p);
        let pl = self.player_mut(p);
        pl.abnormal_today = Bool::ite(&pc, &Bool::TRUE, &pl.abnormal_today);
    }

    /// Runs `f(game, succeeded)` under an unspent `wakes_as(p, ab)` (not marked `Reminder::Used`),
    /// passing `succeeded` (`works`).
    pub fn use_ability<R: Default>(
        &mut self,
        p: PlayerId,
        ab: Ability,
        f: impl FnOnce(&mut Self, Bool) -> R,
    ) -> R {
        let unused = !self.player(p).has_token(ab, Reminder::Used);
        let attempted = self.player(p).wakes_as(ab) & &unused;
        let succeeded = self.works(p, ab) & &unused;
        self.when(attempted, |g| f(g, succeeded))
    }

    /// Runs `f(game, succeeded)` via `use_ability` and marks `Reminder::Used` in worlds where it
    /// is attempted.
    pub fn consume_ability<R: Default>(
        &mut self,
        p: PlayerId,
        ab: Ability,
        f: impl FnOnce(&mut Self, Bool) -> R,
    ) -> R {
        self.use_ability(p, ab, |g, succeeded| {
            g.place_token(p, ab, Reminder::Used);
            f(g, succeeded)
        })
    }

    /// True if `pred` holds for at least one player.
    pub fn any_player(&self, pred: impl Fn(PlayerId) -> Bool) -> Bool {
        Bool::any(self.player_ids().map(pred))
    }

    /// Returns a symbolic count of how many players satisfy `pred`.
    pub fn count_players(&self, pred: impl Fn(PlayerId) -> Bool) -> Sym<usize> {
        let bits: Vec<Bool> = self.player_ids().map(pred).collect();
        Sym::count(&bits)
    }

    /// Returns a symbolic count of currently living players.
    pub fn living_count(&self) -> Sym<usize> {
        self.count_players(|p| self.player(p).is_alive())
    }

    /// First living player clockwise (`clockwise = true`) or counter-clockwise from `seat`.
    pub fn alive_neighbor(&self, seat: PlayerId, clockwise: bool) -> Sym<PlayerId> {
        let n = self.players.len();
        let mut all_between_dead = Bool::TRUE;
        let mut choices = Vec::with_capacity(n - 1);
        for step in 1..n {
            let other = if clockwise {
                PlayerId::from_index((seat.index() + step) % n)
            } else {
                PlayerId::from_index((seat.index() + n - step) % n)
            };
            let is_neighbor = &all_between_dead & self.player(other).is_alive();
            choices.push((other, is_neighbor));
            all_between_dead = all_between_dead & !self.player(other).is_alive();
        }
        Sym::from_choices(choices)
    }

    /// Requires that learned info from `actor`'s `ability` matches `truth` when `accurate`,
    /// or is false whenever a working Vortox inverts `actor`'s real Townsfolk ability,
    /// and records Mathematician malfunctions when wrong info results from Vortox or external droisoning.
    pub fn require_info_eq<T: Copy + Eq>(
        &mut self,
        actor: PlayerId,
        ability: Ability,
        accurate: &Bool,
        learned: T,
        truth: impl FnOnce(&Self) -> Sym<T>,
    ) {
        let is_real = self.player(actor).has_ability(ability);
        let int_droisoned = self.internally_droisoned(actor);
        let vortoxed = self.info_vortoxed(actor, ability) & &is_real;
        let track_math = self.tracks_abnormal() && ability != Ability::Mathematician;
        let affected = &vortoxed | (!accurate & !int_droisoned);
        let constrained = accurate | &vortoxed;
        let eval_truth = if track_math {
            &constrained | &affected
        } else {
            constrained.clone()
        };
        self.when(eval_truth, |g| {
            let matches = truth(g).is(learned);
            g.when(constrained, |g| {
                g.require(Bool::ite(&vortoxed, &!matches.clone(), &matches));
            });
            if track_math {
                let wrong = !&matches;
                g.when(&affected & &wrong, |g| g.mark_abnormal(actor));
                g.when(&vortoxed & &wrong, |g| g.monk_abnormal(actor));
                // If an alive Vortox is in play yet a real Townsfolk received true info (e.g. due
                // to Monk protection or a poisoned Vortox), Vortox's ability worked abnormally.
                if ability.character_type() == crate::characters::CharacterType::Townsfolk {
                    g.when(is_real & &matches, |g| g.vortox_abnormal());
                }
            }
        });
    }

    /// Attempts to kill `target` from `source`, attributed to `killer` when caused by a
    /// character's ability (`None` for execution or Lleech host death).
    ///
    /// When `target` is alive: if `!succeeded`, `killer` is marked abnormal without running
    /// interceptors; if `succeeded`, `on_try_kill` hooks run in `Script::kill_order()` and any
    /// protection other than a self-save marks `killer` abnormal.
    pub fn kill(
        &mut self,
        killer: Option<PlayerId>,
        target: PlayerId,
        source: KillSource,
        succeeded: Bool,
    ) {
        let alive = self.player(target).is_alive();
        self.when(alive, |g| {
            if let Some(k) = killer {
                g.when(!&succeeded, |g| g.mark_abnormal(k));
            }
            g.when(succeeded, |g| {
                let mut prevented = Bool::FALSE;
                let mut prevented_by_other = Bool::FALSE;
                let interceptors = g.script.kill_order().to_vec();
                for ab in interceptors {
                    let still_dying = !&prevented;
                    let saved =
                        g.when(still_dying.clone(), |g| ab.on_try_kill(g, target, source))
                            & still_dying;
                    let self_save = ab == Ability::Lleech && killer == Some(target);
                    if !self_save {
                        prevented_by_other = prevented_by_other | &saved;
                    }
                    prevented = prevented | saved;
                }
                if let Some(k) = killer {
                    g.when(prevented_by_other, |g| g.mark_abnormal(k));
                }
                g.when(!prevented, |g| {
                    let abilities: Vec<Ability> = g
                        .script
                        .all_characters()
                        .iter()
                        .map(|c| c.ability())
                        .collect();

                    // Death-triggered abilities owned by `target` (while `target` still holds them).
                    for &ab in &abilities {
                        ab.on_death(g, target, source);
                    }

                    let pc = g.path_cond.clone();
                    let loses_base_tokens = &pc
                        & !g.player(target)
                            .character
                            .matches(Character::works_while_dead);
                    let pl = g.player_mut(target);
                    pl.alive = Bool::ite(&pc, &Bool::FALSE, &pl.alive);
                    pl.clear_base_tokens(&loses_base_tokens);
                    pl.clear_granted_abilities_on_death(&pc);

                    // World reactions immediately after `target` dies (Lleech host, Pixie, etc.).
                    for &ab in &abilities {
                        ab.on_player_died(g, target, source);
                    }
                });
            });
        });
    }

    /// Records that Good wins under the current symbolic path condition.
    pub fn good_wins(&mut self) {
        self.good_wins = Bool::ite(&self.path_cond, &Bool::TRUE, &self.good_wins);
    }

    /// Records that Evil wins under the current symbolic path condition.
    pub fn evil_wins(&mut self) {
        self.evil_wins = Bool::ite(&self.path_cond, &Bool::TRUE, &self.evil_wins);
    }

    /// Returns a symbolic `Bool` that is true in worlds where either team has won.
    pub fn is_game_over(&self) -> Bool {
        &self.good_wins | &self.evil_wins
    }

    /// Asserts that neither team has won yet (the game is still ongoing).
    pub fn require_ongoing(&mut self) {
        self.forbid(self.is_game_over());
    }

    /// Returns `true` if there exists a consistent world where the game is still ongoing.
    pub fn can_be_ongoing(&mut self) -> bool {
        let ongoing = !self.is_game_over();
        self.solver.solve_assuming(&[&ongoing])
    }

    /// Returns `true` if there exists a consistent world where `team` has won.
    pub fn can_win(&mut self, team: Alignment) -> bool {
        let win = match team {
            Alignment::Good => self.good_wins.clone(),
            Alignment::Evil => self.evil_wins.clone(),
        };
        self.solver.solve_assuming(&[&win])
    }

    /// Runs a Night phase, enforces the resulting game status (`Ongoing`, else `Evil` win, else
    /// `Good` win), narrows the game state, and prints the updated status table.
    ///
    /// Returns `Err(InconsistentError)` if no valid world satisfies the recorded night events.
    pub fn night(
        &mut self,
        build: impl FnOnce(&mut Night),
    ) -> Result<PhaseOutcome, InconsistentError> {
        let started = Instant::now();
        let outcome = self.night_phase(build)?;
        Self::print_status(
            &format!("After Night {}", self.night_number),
            outcome.status,
            &outcome.analysis,
            started.elapsed(),
        );
        Ok(outcome)
    }

    /// Runs a Day phase, enforces the resulting game status (`Ongoing`, else `Evil` win, else
    /// `Good` win), narrows the game state, and prints the updated status table.
    ///
    /// Returns `Err(InconsistentError)` if no valid world satisfies the recorded day events.
    pub fn day<'a>(
        &mut self,
        build: impl FnOnce(&mut Day<'a>),
    ) -> Result<PhaseOutcome, InconsistentError> {
        let started = Instant::now();
        let outcome = self.day_phase(build)?;
        Self::print_status(
            &format!("After Day {}", self.night_number),
            outcome.status,
            &outcome.analysis,
            started.elapsed(),
        );
        Ok(outcome)
    }

    /// Runs a Night phase with full status resolution and narrowing, without printing status.
    #[cfg(test)]
    pub fn night_internal(
        &mut self,
        build: impl FnOnce(&mut Night),
    ) -> Result<PhaseOutcome, InconsistentError> {
        self.night_phase(build)
    }

    /// Runs a Day phase with full status resolution and narrowing, without printing status.
    #[cfg(test)]
    pub fn day_internal<'a>(
        &mut self,
        build: impl FnOnce(&mut Day<'a>),
    ) -> Result<PhaseOutcome, InconsistentError> {
        self.day_phase(build)
    }

    fn night_phase(
        &mut self,
        build: impl FnOnce(&mut Night),
    ) -> Result<PhaseOutcome, InconsistentError> {
        self.advance_night(build);
        let label = format!("After Night {}", self.night_number);
        self.finish_phase(&label)
    }

    fn day_phase<'a>(
        &mut self,
        build: impl FnOnce(&mut Day<'a>),
    ) -> Result<PhaseOutcome, InconsistentError> {
        self.advance_day(build);
        let label = format!("After Day {}", self.night_number);
        self.finish_phase(&label)
    }

    fn finish_phase(&mut self, label: &str) -> Result<PhaseOutcome, InconsistentError> {
        if !self.solver.solve() {
            return Err(InconsistentError {
                phase: label.to_string(),
            });
        }

        let status = if self.can_be_ongoing() {
            self.require_ongoing();
            GameStatus::Ongoing
        } else if self.can_win(Alignment::Evil) {
            let evil = self.evil_wins.clone();
            self.require(evil);
            GameStatus::GameOver(Alignment::Evil)
        } else if self.can_win(Alignment::Good) {
            let good = self.good_wins.clone();
            self.require(good);
            GameStatus::GameOver(Alignment::Good)
        } else {
            return Err(InconsistentError {
                phase: label.to_string(),
            });
        };

        let analysis = Analysis::narrow(self).ok_or_else(|| InconsistentError {
            phase: label.to_string(),
        })?;
        Ok(PhaseOutcome { status, analysis })
    }

    fn print_status(label: &str, status: GameStatus, analysis: &Analysis, elapsed: Duration) {
        println!(
            "\n=== {label} ({elapsed:?}, {} SAT calls) ===\n{analysis}Status: {status}",
            analysis.sat_calls
        );
    }

    /// Non-destructively computes and prints the narrowed superposition (plus one concrete sample
    /// Grimoire world with reminder tokens) under the assumptions built by `build`, without
    /// modifying `self`.
    ///
    /// Returns `None` if no consistent world satisfies the assumptions.
    pub fn inspect(
        &mut self,
        label: &str,
        build: impl FnOnce(&mut Assumptions<'_>),
    ) -> Option<Analysis> {
        let started = Instant::now();
        let mut assumptions = Assumptions {
            game: self,
            conds: Vec::new(),
        };
        build(&mut assumptions);
        let conds = assumptions.conds;
        let refs: Vec<&Bool> = conds.iter().collect();

        let Some(analysis) = Analysis::under(self, &refs) else {
            println!(
                "\n=== Inspect: {label} ({:?}) ===\n  Impossible (UNSAT)",
                started.elapsed()
            );
            return None;
        };
        println!(
            "\n=== Inspect: {label} ({:?}, {} SAT calls) ===\n{analysis}",
            started.elapsed(),
            analysis.sat_calls
        );
        if let Some(world) = World::sample_under(self, &refs) {
            println!("Sample world:\n{world}");
        }
        Some(analysis)
    }

    fn advance_night(&mut self, build: impl FnOnce(&mut Night)) {
        self.require_ongoing();

        let mut night = Night::default();
        build(&mut night);

        self.night_number += 1;
        self.current_night = Some(night);

        if self.is_first_night() {
            let all_chars = self.script.all_characters().to_vec();
            for &ch in &all_chars {
                for p in self.player_ids() {
                    let cond = self.player(p).character.is(ch);
                    self.when(cond, |g| ch.ability().on_ability_init(g, p));
                }
            }
            let bluffs = self.bluffs.clone();
            for ch in all_chars {
                ch.setup(self, &bluffs);
            }
        }
        let pending = std::mem::take(&mut self.pending_inits);
        for (p, ab, cond) in pending {
            self.when(cond & self.player(p).has_ability(ab), |g| {
                ab.on_ability_init(g, p);
            });
        }

        let steps = self.script.night_order().to_vec();
        for ab in steps {
            for p in self.player_ids() {
                ab.night(self, p);
            }
        }

        let night = self.current_night.take().expect("current_night set");
        night.finish(self);
        self.barber_triggered = Bool::FALSE;
        self.update_standard_win_conditions();
    }

    fn advance_day<'a>(&mut self, build: impl FnOnce(&mut Day<'a>)) {
        self.require_ongoing();

        let mut day = Day::default();
        build(&mut day);

        self.executed_died_today = Bool::FALSE;
        self.executed_character_today = Sym::empty();
        for pl in &mut self.players {
            pl.abnormal_today = Bool::FALSE;
        }

        let abilities: Vec<Ability> = self
            .script
            .all_characters()
            .iter()
            .map(|c| c.ability())
            .collect();
        for &ab in &abilities {
            ab.day(self, &day);
        }

        if let Some(victim) = day.executed() {
            let was_alive = self.player(victim).is_alive();
            self.kill(None, victim, KillSource::Execution, Bool::TRUE);
            self.executed_died_today = was_alive & !self.player(victim).is_alive();
            self.executed_character_today = self.player(victim).character.clone();
            let died = self.executed_died_today.clone();
            let victim_evil = self.player(victim).is_evil();
            let victim_char = self.executed_character_today.clone();
            self.recent_executee_evil = Bool::ite(&died, &victim_evil, &self.recent_executee_evil);
            self.recent_executee_character =
                Sym::ite(&died, &victim_char, &self.recent_executee_character);
        }

        for &ab in &abilities {
            ab.dusk(self, &day);
        }

        self.update_standard_win_conditions();
    }

    fn update_standard_win_conditions(&mut self) {
        let ongoing = !self.is_game_over();
        self.when(ongoing, |g| {
            let mm_active = g.mastermind_active();
            let demon_alive = g.any_player(|p| {
                let pl = g.player(p);
                pl.is_alive()
                    & pl.is_demon()
                    & !pl.has_token(Ability::Lleech, Reminder::Used)
            });
            g.when(!demon_alive & !&mm_active, |g| g.good_wins());

            let two_or_fewer = g.living_count().matches(|c| c <= 2);
            let good_not_won = !g.good_wins.clone();
            g.when(two_or_fewer & good_not_won & !mm_active, |g| g.evil_wins());
        });
    }
}

#[cfg(test)]
mod tests {
    use crate::analysis::{Analysis, LifeStatus};
    use crate::characters::{Ability, Character::*};
    use crate::sat::Sym;
    use crate::testutil::TestGame;

    #[test]
    fn granted_ability_differs_from_character_and_resets_on_character_swap() {
        let (mut g, [vortox, da, carol, dave, eve]) =
            TestGame::new([Vortox, DevilsAdvocate, TeaLady, Gambler, Clockmaker], 5);

        // Carol is TeaLady, granted a real Clockmaker ability (like Pixie gaining Clockmaker).
        g.grant_ability(carol, Ability::TeaLady, &Sym::constant(Ability::Clockmaker));

        // Night 1: both Eve (innate Clockmaker) and Carol (granted Clockmaker) wake once.
        // Vortox (seat 1) sits next to DA (seat 2), so true distance is 1 -> Vortox inverts to != 1.
        g.night(|n| {
            n.point(da, vortox);
            n.learn_number(eve, 2);
            n.learn_number(carol, 2);
        }).unwrap();

        // Day 1: execute Eve (real Clockmaker) to satisfy Vortox.
        g.day(|d| {
            d.execute(eve);
        }).unwrap();

        // Night 2: Dave gambles Carol as Clockmaker (WRONG — Carol's Character is still TeaLady,
        // even though she holds Clockmaker's Ability), so Dave dies to his own gamble!
        g.night(|n| {
            n.point(da, carol);
            n.gamble(dave, carol, Clockmaker);
            n.point(vortox, eve);
        }).unwrap();
        let n2 = Analysis::narrow(&mut g).unwrap();
        assert_eq!(n2.player(dave).status, LifeStatus::Dead);

        // Day 2: execute Carol (saved by DA so 3 remain alive), then replace Carol with Clockmaker.
        // Layer 0 Clockmaker is fresh even though Carol spent layer 1 Clockmaker on Night 1.
        g.day(|d| {
            d.execute(carol);
        }).unwrap();
        g.replace_character(carol, &Sym::constant(Clockmaker));
        g.night(|n| {
            n.point(da, vortox);
            n.point(vortox, eve);
            n.learn_number(carol, 2);
        }).expect("Swapped Clockmaker should get a fresh number");
    }

    #[test]
    fn ability_stack_superposition_truncates_descendants_independently() {
        use crate::game::Game;
        use crate::player::StartingRole::*;
        use crate::script::Script;

        let script = Script::new(&[TeaLady, Fool, Empath, Monk, Poisoner, Pukka]);
        let mut g = Game::new(
            script,
            &[
                ("P1", Demon { bluffs: vec![] }),
                ("P2", Minion),
                ("P3", Good),
                ("P4", Good),
                ("P5", Good),
            ],
        );
        let carol = g.player_id("P3");

        // Carol is in a superposition of TeaLady (W1) or Fool (W2).
        let is_tea_lady = g.player(carol).character.is(TeaLady);
        let is_fool = g.player(carol).character.is(Fool);
        g.require(&is_tea_lady | &is_fool);

        // Build nested stacks: W1 = [TeaLady, Fool, Empath], W2 = [Fool, TeaLady, Empath].
        g.grant_ability(carol, Ability::TeaLady, &Sym::constant(Ability::Fool));
        g.when(is_fool.clone(), |g| {
            g.grant_ability(carol, Ability::Fool, &Sym::constant(Ability::TeaLady));
        });
        g.when(is_tea_lady.clone(), |g| {
            g.grant_ability(carol, Ability::Fool, &Sym::constant(Ability::Empath));
        });
        g.when(is_fool.clone(), |g| {
            g.grant_ability(carol, Ability::TeaLady, &Sym::constant(Ability::Empath));
        });

        // Fool replaces its granted ability with Monk:
        //   W1 (Fool at depth 1): pops Empath -> [TeaLady, Fool, Monk]
        //   W2 (Fool at depth 0): pops BOTH TeaLady and Empath -> [Fool, Monk]
        g.grant_ability(carol, Ability::Fool, &Sym::constant(Ability::Monk));

        let has_tea_lady = g.player(carol).has_ability(Ability::TeaLady);
        let has_fool = g.player(carol).has_ability(Ability::Fool);
        let has_monk = g.player(carol).has_ability(Ability::Monk);
        let has_empath = g.player(carol).has_ability(Ability::Empath);

        assert!(g.solver.solve_assuming(&[
            &is_tea_lady,
            &has_tea_lady,
            &has_fool,
            &has_monk,
            &!has_empath.clone()
        ]));
        assert!(!g.solver.solve_assuming(&[&is_tea_lady, &has_empath]));

        assert!(g.solver.solve_assuming(&[
            &is_fool,
            &has_fool,
            &has_monk,
            &!has_tea_lady.clone(),
            &!has_empath.clone()
        ]));
        assert!(!g.solver.solve_assuming(&[&is_fool, &has_tea_lady]));
        assert!(!g.solver.solve_assuming(&[&is_fool, &has_empath]));
    }

    #[test]
    fn illusion_propagation_and_revoke() {
        let (mut g, [carol]) = TestGame::new_with_out_of_play([TeaLady], &[Fool, Empath], 5);

        // Grant wake-only illusion Fool* above TeaLady, then stack Empath above Fool*.
        g.grant_illusion(carol, Ability::TeaLady, &Sym::constant(Ability::Fool));
        g.grant_ability(carol, Ability::Fool, &Sym::constant(Ability::Empath));

        let wakes_empath = g.game.player(carol).wakes_as(Ability::Empath);
        let has_empath = g.game.player(carol).has_ability(Ability::Empath);
        g.assert_true(&wakes_empath);
        g.assert_false(&has_empath);

        // Revoking TeaLady's grant pops both Fool* and Empath*.
        g.revoke_ability(carol, Ability::TeaLady);
        let wakes_after = g.game.player(carol).wakes_as(Ability::Empath);
        g.assert_false(&wakes_after);
    }

    #[test]
    fn ability_scoped_poison_clears_on_character_swap() {
        let (mut g, [pukka, poisoner, empath]) = TestGame::new([Pukka, Poisoner, Empath], 5);
        let t1 = g.player(GenericTown);

        g.night(|n| {
            n.point(poisoner, empath);
            n.point(pukka, t1);
            n.learn_number(empath, 2);
        }).unwrap();
        let droisoned = g.droisoned(empath);
        g.assert_true(&droisoned);

        // Swapping Poisoner out of Poisoner clears layer-0 Poisoned token -> Empath is healthy!
        g.replace_character(poisoner, &Sym::constant(TeaLady));
        let droisoned_after = g.droisoned(empath);
        g.assert_false(&droisoned_after);
    }

    #[test]
    fn night_returns_err_when_inconsistent() {
        let (mut g, [empath]) = TestGame::new([Empath], 5);
        // Empath sits between two Good seats (true = 0) with no droisoning or Vortox.
        let res = g.game.night(|n| {
            n.learn_number(empath, 2);
        });
        assert!(res.is_err());
    }

    #[test]
    fn day_prefers_ongoing_and_commits_constraint() {
        use super::{Game, GameStatus};
        use crate::alignment::Alignment;
        use crate::player::{PlayerId, StartingRole::*};
        use crate::script::Script;

        let script = Script::new(&[GenericTown, Damsel, GenericMinion, GenericDemon]);
        let mut g = Game::new(
            script,
            &[
                ("P1", Demon { bluffs: vec![] }),
                ("P2", Minion),
                ("P3", Good),
                ("P4", Good),
                ("P5", Good),
                ("P6", Good),
            ],
        );
        let [_p1, p2, p3, _p4, _p5, _p6] = std::array::from_fn(PlayerId::from_index);

        let n1 = g
            .night(|n| {
                n.learn_character(p2, Damsel);
            })
            .unwrap();
        assert_eq!(n1.status, GameStatus::Ongoing);

        // Minion guesses P3 as Damsel: Evil wins if P3 is Damsel, ongoing if another Good seat is.
        // day() must keep the game ongoing and permanently eliminate P3 being Damsel.
        let d1 = g
            .day(|d| {
                d.damsel_guess(p2, p3);
            })
            .unwrap();
        assert_eq!(d1.status, GameStatus::Ongoing);
        assert!(!d1.analysis.player(p3).possible_characters.contains(&Damsel));
        assert!(!g.can_win(Alignment::Evil));
    }

    #[test]
    fn day_prefers_evil_victory_over_good_victory_when_no_ongoing_world() {
        use super::{Game, GameStatus};
        use crate::alignment::Alignment;
        use crate::player::{PlayerId, StartingRole::*};
        use crate::script::Script;

        let script = Script::new(&[GenericTown, Damsel, GenericMinion, GenericDemon]);
        let mut g = Game::new(
            script,
            &[
                ("P1", Demon { bluffs: vec![] }),
                ("P2", Minion),
                ("P3", Good),
                ("P4", Good),
                ("P5", Good),
                ("P6", Good),
            ],
        );
        let [p1, p2, p3, _p4, _p5, _p6] = std::array::from_fn(PlayerId::from_index);

        g.night(|n| {
            n.learn_character(p2, Damsel);
        })
        .unwrap();

        // Minion guesses P3 as Damsel AND Town executes Demon P1:
        // - If P3 is Damsel -> Evil wins on the Damsel guess.
        // - If P3 is not Damsel -> Demon P1 dies by execution -> Good wins.
        // No ongoing world remains, so day() must try Evil victory first and commit it.
        let d1 = g
            .day(|d| {
                d.damsel_guess(p2, p3);
                d.execute(p1);
            })
            .unwrap();
        assert_eq!(d1.status, GameStatus::GameOver(Alignment::Evil));
        assert_eq!(d1.analysis.player(p3).possible_characters, vec![Damsel]);
        assert!(!g.can_win(Alignment::Good));
    }

    #[test]
    fn day_resolves_good_victory_and_blocks_further_phases() {
        use super::GameStatus;
        use crate::alignment::Alignment;

        let (mut g, []) = TestGame::new([], 5);
        let demon = g.player(GenericDemon);

        g.game.night(|_| {}).unwrap();
        let d1 = g
            .game
            .day(|d| {
                d.execute(demon);
            })
            .unwrap();
        assert_eq!(d1.status, GameStatus::GameOver(Alignment::Good));

        // Advancing after the game is over must fail as inconsistent.
        assert!(g.game.night(|_| {}).is_err());
    }

    #[test]
    fn inspect_queries_assumptions_without_mutating_game() {
        use super::Game;
        use crate::script::Script;

        let script = Script::new(&[Clockmaker, Empath, GenericTown, Drunk, GenericMinion, GenericDemon]);
        let mut b = Game::builder(script);
        let _demon = b.demon("Demon", []);
        let _minion = b.minion("Minion");
        let alice = b.good("Alice");
        let bob = b.good("Bob");
        let _carol = b.good("Carol");
        let _dave = b.good("Dave");
        let mut g = b.build();

        g.night_internal(|n| {
            n.learn_number(alice, 1);
            n.learn_number(bob, 1);
        })
        .unwrap();

        let a = g
            .inspect("Alice is Drunk", |a| {
                a.character(alice, Drunk).alive(bob);
            })
            .unwrap();
        assert_eq!(a.player(alice).possible_characters, vec![Drunk]);
        assert!(!a.player(bob).possible_characters.contains(&Drunk));

        assert!(g
            .inspect("Both Drunk", |a| {
                a.character(alice, Drunk).character(bob, Drunk);
            })
            .is_none());

        // Still untouched after both queries.
        let b_res = g
            .inspect("Bob is Drunk", |a| {
                a.character(bob, Drunk);
            })
            .unwrap();
        assert_eq!(b_res.player(bob).possible_characters, vec![Drunk]);
    }

    #[test]
    fn two_alive_prefers_evil_win_when_demon_may_be_alive_and_good_win_when_demon_dead() {
        use super::{Game, GameStatus};
        use crate::alignment::Alignment;
        use crate::script::Script;

        let run_scenario = |force_lleech: bool| {
            // 5 players: Demon in [Pukka, Lleech], Minion, Gambler, and two GenericTown seats.
            let script = Script::new(&[Pukka, Lleech, GenericMinion, Gambler, GenericTown]);
            let mut b = Game::builder(script);
            let demon = b.demon("Demon", []);
            let minion = b.minion("Minion");
            let gambler = b.good("Gambler");
            let t1 = b.good("T1");
            let t2 = b.good("T2");
            let mut g = b.build();
            g.set_character(gambler, Gambler);
            g.set_character(t1, GenericTown);
            g.set_character(t2, GenericTown);
            if force_lleech {
                g.set_character(demon, Lleech);
            }

            // Night 1: Demon points at t1 (Pukka poisons t1; Lleech chooses t1 as host).
            g.night_internal(|n| {
                n.point(demon, t1);
            })
            .unwrap();
            // Day 1: Execute Minion -> 4 alive (demon, gambler, t1, t2).
            g.day_internal(|d| {
                d.execute(minion);
            })
            .unwrap();

            // Night 2: Gambler guesses Demon = Lleech, and Demon points at t1:
            // - Lleech world: Gambler survives (right), Lleech kills host t1 -> t1 & Demon die ->
            //   2 alive (gambler, t2), Demon DEAD -> Good wins.
            // - Pukka world: Gambler dies (wrong), Pukka kills prev target t1 ->
            //   2 alive (demon, t2), Demon ALIVE -> Evil wins.
            let outcome = g
                .night_internal(|n| {
                    n.gamble(gambler, demon, Lleech);
                    n.point(demon, t1);
                })
                .unwrap();
            (outcome, demon, gambler, t1, t2)
        };

        // In [Pukka, Lleech] superposition: every world has 2 alive (no ongoing world), so Evil
        // wins the superposition and locks Demon into alive Pukka.
        let (evil_out, demon, gambler, t1, t2) = run_scenario(false);
        assert_eq!(evil_out.status, GameStatus::GameOver(Alignment::Evil));
        assert_eq!(evil_out.analysis.player(demon).possible_characters, vec![Pukka]);
        assert_eq!(evil_out.analysis.player(demon).status, LifeStatus::Alive);
        assert_eq!(evil_out.analysis.player(t2).status, LifeStatus::Alive);
        assert_eq!(evil_out.analysis.player(gambler).status, LifeStatus::Dead);
        assert_eq!(evil_out.analysis.player(t1).status, LifeStatus::Dead);

        // When Demon is forced to Lleech: 2 alive (gambler, t2) and Demon is dead -> Good wins!
        let (good_out, demon, gambler, t1, t2) = run_scenario(true);
        assert_eq!(good_out.status, GameStatus::GameOver(Alignment::Good));
        assert_eq!(good_out.analysis.player(demon).status, LifeStatus::Dead);
        assert_eq!(good_out.analysis.player(t1).status, LifeStatus::Dead);
        assert_eq!(good_out.analysis.player(gambler).status, LifeStatus::Alive);
        assert_eq!(good_out.analysis.player(t2).status, LifeStatus::Alive);
    }
}
