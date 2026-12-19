use crate::characters::{Ability, CharacterBehavior, CharacterType};
use crate::events::KillSource;
use crate::game::Game;
use crate::player::PlayerId;

/// Test-only no-op Townsfolk (may appear in multiple seats).
pub struct GenericTown;
impl CharacterBehavior for GenericTown {
    const TYPE: CharacterType = CharacterType::Townsfolk;
    const UNIQUE: bool = false;
}

/// Test-only no-op Outsider (may appear in multiple seats).
pub struct GenericOutsider;
impl CharacterBehavior for GenericOutsider {
    const TYPE: CharacterType = CharacterType::Outsider;
    const UNIQUE: bool = false;
}

/// Test-only no-op Minion (may appear in multiple seats).
pub struct GenericMinion;
impl CharacterBehavior for GenericMinion {
    const TYPE: CharacterType = CharacterType::Minion;
    const UNIQUE: bool = false;
}

/// Test-only Demon: each night, may optionally choose a player to die (`KillSource::Demon`).
pub struct GenericDemon;
impl CharacterBehavior for GenericDemon {
    const TYPE: CharacterType = CharacterType::Demon;

    fn night(game: &mut Game, p: PlayerId) {
        game.use_ability(p, Ability::GenericDemon, |g, succeeded| {
            g.maybe_point(p, |g, target| {
                g.kill(Some(p), target, KillSource::Demon, succeeded.clone());
            });
        });
    }
}
