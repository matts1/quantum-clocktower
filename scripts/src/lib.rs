use quantum::characters::Character;
use quantum::script::Script;

/// The full 24-character Quantum Tips script (13 Townsfolk, 4 Outsiders, 4 Minions, 3 Demons).
pub fn quantum_tips() -> Script {
    use Character::*;
    Script::new(&[
        // Townsfolk (13)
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
        // Outsiders (4)
        Drunk,
        Damsel,
        Puzzlemaster,
        Barber,
        // Minions (4)
        Poisoner,
        DevilsAdvocate,
        Baron,
        Mastermind,
        // Demons (3)
        Pukka,
        Vortox,
        Lleech,
    ])
}
