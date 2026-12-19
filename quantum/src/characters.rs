use crate::alignment::Alignment;
use crate::events::{Day, KillSource};
use crate::game::Game;
use crate::player::PlayerId;
use crate::sat::Bool;
use strum::{Display, EnumIter};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Display, EnumIter)]
pub enum CharacterType {
    Townsfolk,
    Outsider,
    Minion,
    Demon,
}

/// Rules and lifecycle hooks implemented by each Blood on the Clocktower character.
///
/// Every character declares its `TYPE`; `EXTRA_OUTSIDERS`, `WORKS_WHILE_DEAD`, and all
/// lifecycle hooks default to zero/false/no-ops so each character file only defines what it uses.
pub trait CharacterBehavior {
    /// Which category (`Townsfolk`, `Outsider`, `Minion`, `Demon`) this character belongs to.
    const TYPE: CharacterType;

    /// Extra Outsiders added during setup when this character is in play (e.g. `2` for Baron).
    const EXTRA_OUTSIDERS: usize = 0;

    /// Whether at most one player may hold this character in the bag (false for test-only generics).
    const UNIQUE: bool = true;

    /// Whether this ability's base tokens persist after its holder dies (e.g. Puzzlemaster).
    const WORKS_WHILE_DEAD: bool = false;

    /// Start-of-game bag rules run once in `Game::new` (e.g. Drunk's out-of-play Townsfolk).
    fn setup(_game: &mut Game, _bluffs: &[Character]) {}

    /// Runs immediately when `player` gains this ability (at start of Night 1 or mid-game via
    /// `grant_ability`, `swap_characters`, or `replace_character`).
    fn on_ability_init(_game: &mut Game, _player: PlayerId) {}

    /// Night-phase behavior for `player`, invoked in `Script::night_order()`.
    fn night(_game: &mut Game, _player: PlayerId) {}

    /// Day behavior run before execution (e.g. Damsel guesses).
    fn day(_game: &mut Game, _day: &Day) {}

    /// Dusk behavior run after execution (e.g. Vortox no-execution wins).
    fn dusk(_game: &mut Game, _day: &Day) {}

    /// Intercepts an attempted kill on `target` from `source`, invoked in `Script::kill_order()`.
    /// Returns a `Bool` true in worlds where this ability prevents `target`'s death.
    fn on_try_kill(_game: &mut Game, _target: PlayerId, _source: KillSource) -> Bool {
        Bool::FALSE
    }

    /// Runs right before `victim` dies (while `victim` still holds their abilities and tokens),
    /// for death-triggered abilities owned by `victim` (e.g. Barber, Ravenkeeper).
    fn on_death(_game: &mut Game, _victim: PlayerId, _source: KillSource) {}

    /// Runs immediately after `victim` dies (after `alive` becomes false),
    /// for world reactions to another player's death (e.g. Lleech host death, Pixie trigger).
    fn on_player_died(_game: &mut Game, _victim: PlayerId, _source: KillSource) {}
}

macro_rules! define_character_enums {
    ($( $(#[$meta:meta])* $variant:ident ),* $(,)?) => {
        /// True character identity seated in the Grimoire (checked by setup, Gambler, Undertaker, etc.).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Display, EnumIter)]
        #[strum(serialize_all = "title_case")]
        pub enum Character {
            $( $(#[$meta])* $variant, )*
        }

        /// In-game ability a player can hold or wake as (usually `character.ability()`,
        /// but can differ for Drunk, Pixie, Cannibal, etc.).
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Display, EnumIter)]
        #[strum(serialize_all = "title_case")]
        pub enum Ability {
            $( $(#[$meta])* $variant, )*
        }

        impl Character {
            /// Returns the innate `Ability` corresponding to this character.
            pub const fn ability(self) -> Ability {
                match self {
                    $( Self::$variant => Ability::$variant, )*
                }
            }

            /// Returns which category (`Townsfolk`, `Outsider`, `Minion`, `Demon`) this character belongs to.
            pub const fn character_type(self) -> CharacterType {
                match self {
                    $( Self::$variant => $variant::TYPE, )*
                }
            }

            /// Returns extra Outsiders added during setup when this character is in play.
            pub const fn extra_outsiders(self) -> usize {
                match self {
                    $( Self::$variant => $variant::EXTRA_OUTSIDERS, )*
                }
            }

            /// Returns whether at most one player may hold this character in the bag.
            pub const fn is_unique(self) -> bool {
                match self {
                    $( Self::$variant => $variant::UNIQUE, )*
                }
            }

            /// Returns whether this character's innate ability keeps its tokens after death.
            pub const fn works_while_dead(self) -> bool {
                match self {
                    $( Self::$variant => $variant::WORKS_WHILE_DEAD, )*
                }
            }

            /// Runs start-of-game bag rules once when the bag is dealt.
            pub fn setup(self, game: &mut Game, bluffs: &[Character]) {
                match self {
                    $( Self::$variant => $variant::setup(game, bluffs), )*
                }
            }
        }

        impl Ability {
            /// Returns the `Character` that owns this ability by default.
            pub const fn character(self) -> Character {
                match self {
                    $( Self::$variant => Character::$variant, )*
                }
            }

            /// Returns which category (`Townsfolk`, `Outsider`, `Minion`, `Demon`) this ability belongs to.
            pub const fn character_type(self) -> CharacterType {
                self.character().character_type()
            }

            /// Runs immediately when `player` gains this ability (always during a Night phase).
            pub fn on_ability_init(self, game: &mut Game, player: PlayerId) {
                match self {
                    $( Self::$variant => $variant::on_ability_init(game, player), )*
                }
            }

            /// Runs night-phase behavior for `player`, invoked in `Script::night_order()`.
            pub fn night(self, game: &mut Game, player: PlayerId) {
                match self {
                    $( Self::$variant => $variant::night(game, player), )*
                }
            }

            /// Runs day behavior before execution.
            pub fn day(self, game: &mut Game, day: &Day) {
                match self {
                    $( Self::$variant => $variant::day(game, day), )*
                }
            }

            /// Runs dusk behavior after execution.
            pub fn dusk(self, game: &mut Game, day: &Day) {
                match self {
                    $( Self::$variant => $variant::dusk(game, day), )*
                }
            }

            /// Intercepts an attempted kill on `target` from `source`.
            pub fn on_try_kill(self, game: &mut Game, target: PlayerId, source: KillSource) -> Bool {
                match self {
                    $( Self::$variant => $variant::on_try_kill(game, target, source), )*
                }
            }

            /// Runs death triggers owned by `victim` right before `victim` loses their abilities.
            pub fn on_death(self, game: &mut Game, victim: PlayerId, source: KillSource) {
                match self {
                    $( Self::$variant => $variant::on_death(game, victim, source), )*
                }
            }

            /// Runs world reactions immediately after `victim` dies.
            pub fn on_player_died(self, game: &mut Game, victim: PlayerId, source: KillSource) {
                match self {
                    $( Self::$variant => $variant::on_player_died(game, victim, source), )*
                }
            }
        }
    };
}

macro_rules! define_characters {
    (
        $( $(#[$meta:meta])* $variant:ident ),* $(,)?;
        test_only:
        $( $test_variant:ident ),* $(,)?
    ) => {
        paste::paste! {
            $( mod [<$variant:snake>]; use [<$variant:snake>]::$variant; )*
        }
        #[cfg(test)]
        use crate::testutil::characters::{ $( $test_variant ),* };

        #[cfg(not(test))]
        define_character_enums! { $( $(#[$meta])* $variant ),* }

        #[cfg(test)]
        define_character_enums! { $( $(#[$meta])* $variant ),*, $( $test_variant ),* }
    };
}

define_characters! {
    // Townsfolk
    Clockmaker,
    Pixie,
    Empath,
    Mathematician,
    Gambler,
    Undertaker,
    Monk,
    Lycanthrope,
    Gossip,
    Ravenkeeper,
    Fool,
    TeaLady,
    Cannibal,
    // Outsiders
    Drunk,
    Damsel,
    Puzzlemaster,
    Barber,
    // Minions
    Poisoner,
    #[strum(serialize = "Devil's Advocate")]
    DevilsAdvocate,
    Baron,
    Mastermind,
    // Demons
    Pukka,
    Vortox,
    Lleech;
    test_only:
    GenericTown,
    GenericOutsider,
    GenericMinion,
    GenericDemon,
}

impl Character {
    /// Returns the default starting alignment for this character.
    pub const fn alignment(self) -> Alignment {
        match self.character_type() {
            CharacterType::Townsfolk | CharacterType::Outsider => Alignment::Good,
            CharacterType::Minion | CharacterType::Demon => Alignment::Evil,
        }
    }
}

/// Global night order in which abilities act each night.
pub const NIGHT_ORDER: &[Ability] = {
    use Ability::*;
    &[
        Cannibal,
        Poisoner,
        Monk,
        DevilsAdvocate,
        Gambler,
        Lycanthrope,
        Pukka,
        Lleech,
        Vortox,
        #[cfg(test)]
        GenericDemon,
        Gossip,
        Barber,
        Undertaker,
        Empath,
        Clockmaker,
        Pixie,
        Mathematician,
        Drunk,
    ]
};

/// Global order in which abilities intercept an attempted kill:
/// passive protections first, then consuming saves (Fool).
pub const KILL_ORDER: &[Ability] = {
    use Ability::*;
    &[Lycanthrope, Lleech, TeaLady, Monk, DevilsAdvocate, Fool]
};
