use quantum::analysis::LifeStatus;
use quantum::characters::Character::*;
use quantum::game::{Game, GameStatus};
use quantum::player::PlayerId;
use quantum::script::Script;

fn five_player_game(script: Script) -> (Game, [PlayerId; 5]) {
    let mut b = Game::builder(script);
    let ids = [
        b.demon("Alice", []),
        b.minion("Bob"),
        b.good("Carol"),
        b.good("Dave"),
        b.good("Eve"),
    ];
    (b.build(), ids)
}

#[test]
fn test_tea_lady_protection_does_not_spend_fool_save() {
    let script = Script::new(&[Fool, TeaLady, Empath, DevilsAdvocate, Vortox]);
    let (mut game, [alice, bob, carol, dave, eve]) = five_player_game(script);
    // Seating: Alice (Vortox), Bob (DA), Carol (Fool), Dave (TeaLady), Eve (Empath).
    // Dave's alive neighbors are Carol (Good) and Eve (Good), so Tea Lady protects Carol!
    game.set_character(alice, Vortox);
    game.set_character(bob, DevilsAdvocate);
    game.set_character(carol, Fool);
    game.set_character(dave, TeaLady);
    game.set_character(eve, Empath);

    game.night(|n| {
        n.point(bob, alice);
        n.learn_number(eve, 0); // Vortox inverts true 1 -> 0
    })
    .unwrap();
    // Day 1: execute Carol — Tea Lady saves Carol WITHOUT spending Carol's Fool ability!
    game.day(|d| {
        d.execute(carol);
    })
    .unwrap();
    // Night 2: Alice kills Dave (Tea Lady), so Carol loses Tea Lady protection.
    game.night(|n| {
        n.point(bob, carol);
        n.point(alice, dave);
        n.learn_number(eve, 0);
    })
    .unwrap();
    // Day 2: execute Bob (to satisfy Vortox; not protected by DA).
    game.day(|d| {
        d.execute(bob);
    })
    .unwrap();
    // Night 3: Alice attacks Carol (now unprotected by Tea Lady!) — Carol's unspent Fool save fires!
    let n3 = game
        .night(|n| {
            n.point(alice, carol);
            n.learn_number(eve, 0);
        })
        .expect("Fool save must still be unspent after Tea Lady save")
        .analysis;
    assert_eq!(n3.player(dave).status, LifeStatus::Dead);
    assert_eq!(n3.player(bob).status, LifeStatus::Dead);
    assert_eq!(n3.player(carol).status, LifeStatus::Alive);
}

#[test]
fn test_pukka_poisoning_poisoner_immediately_suppresses_poisoner() {
    let script = Script::new(&[Empath, TeaLady, Fool, Poisoner, Pukka]);
    let (mut game, [alice, bob, carol, dave, eve]) = five_player_game(script);
    game.set_character(alice, Pukka);
    game.set_character(bob, Poisoner);
    game.set_character(carol, Empath);
    game.set_character(dave, TeaLady);
    game.set_character(eve, Fool);

    // Night 1: Bob (Poisoner) poisons Carol (Empath), then Alice (Pukka) poisons Bob!
    // Because Bob is now poisoned by Pukka, Carol is healthy and MUST learn true 1 (so 2 is invalid).
    assert!(game
        .night(|n| {
            n.point(bob, carol);
            n.point(alice, bob);
            n.learn_number(carol, 2);
        })
        .is_err());
}

#[test]
fn test_10_player_iterative_narrowing_across_nights() {
    let script = Script::new(&[
        Clockmaker,
        Empath,
        Gambler,
        Undertaker,
        Monk,
        Fool,
        TeaLady,
        Drunk,
        Damsel,
        Poisoner,
        DevilsAdvocate,
        Pukka,
        Vortox,
    ]);
    let mut b = Game::builder(script);
    let alice = b.demon("Alice", []);
    let bob = b.good("Bob");
    let carol = b.minion("Carol");
    let dave = b.good("Dave");
    let eve = b.good("Eve");
    let frank = b.good("Frank");
    let grace = b.good("Grace");
    let heidi = b.good("Heidi");
    let ivan = b.good("Ivan");
    let liam = b.minion("Liam");
    let mut game = b.build();

    let n1 = game
        .night(|n| {
            n.point(alice, dave);
            n.point(carol, bob);
            n.point(liam, alice);
            n.learn_number(bob, 3);
            n.learn_number(dave, 2);
        })
        .unwrap()
        .analysis;
    assert_eq!(n1.player(alice).possible_characters, vec![Pukka]);
    assert_eq!(n1.player(carol).possible_characters, vec![Poisoner]);
    assert_eq!(n1.player(liam).possible_characters, vec![DevilsAdvocate]);
    let n1_total: usize = n1.players.iter().map(|p| p.possible_characters.len()).sum();

    game.day(|d| {
        d.execute(carol);
    })
    .unwrap();
    let n2 = game
        .night(|n| {
            n.point(alice, grace);
            n.point(liam, ivan);
            n.point(frank, eve);
            n.gamble(grace, bob, Vortox);
            n.learn_character(eve, Poisoner);
        })
        .unwrap()
        .analysis;
    assert_eq!(n2.player(carol).status, LifeStatus::Dead);
    assert_eq!(n2.player(grace).status, LifeStatus::Unknown);
    assert!(n2.player(eve).possible_characters.contains(&Undertaker));
    let n2_total: usize = n2.players.iter().map(|p| p.possible_characters.len()).sum();
    assert!(n2_total < n1_total, "Night 2 should narrow further");

    game.day(|d| {
        d.execute(liam);
    })
    .unwrap();
    let n3 = game
        .night(|n| {
            n.point(alice, frank);
            n.point(frank, heidi);
            n.learn_character(eve, DevilsAdvocate);
        })
        .unwrap()
        .analysis;
    assert_eq!(n3.player(liam).status, LifeStatus::Dead);
    assert_eq!(n3.player(grace).possible_characters, vec![Gambler]);
    assert!(!n3.player(heidi).possible_characters.contains(&TeaLady));
    let n3_total: usize = n3.players.iter().map(|p| p.possible_characters.len()).sum();
    assert!(n3_total <= n2_total);
    assert!(n3.sat_calls <= n1.sat_calls);
}

#[test]
fn test_full_qtips_script_superposition() {
    // Full 24-character q-tips script (13 Townsfolk, 4 Outsiders, 4 Minions, 3 Demons).
    let qtips = Script::new(&[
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
        Damsel,
        Drunk,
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
    ]);
    assert_eq!(qtips.all_characters().len(), 24);

    let mut b = Game::builder(qtips);
    let p1 = b.demon("P1", [Fool, TeaLady, Ravenkeeper]);
    let p2 = b.minion("P2");
    let _p3 = b.minion("P3");
    let p4 = b.good("P4");
    let p5 = b.good("P5");
    let p6 = b.good("P6");
    let p7 = b.good("P7");
    let p8 = b.good("P8");
    let p9 = b.good("P9");
    let p10 = b.good("P10");
    let mut game = b.build();

    // Night 1 in full superposition: Demon wakes (Pukka or Lleech), one Minion wakes
    // (Poisoner or DA), Pixie/Empath/Clockmaker/Mathematician wake.
    let n1 = game
        .night(|n| {
            n.point(p1, p4);
            n.point(p2, p5);
            n.learn_character(p6, Empath);
            n.learn_number(p7, 0);
            n.learn_number(p8, 1);
            n.learn_number(p9, 0);
        })
        .unwrap();
    assert_eq!(n1.status, GameStatus::Ongoing);

    // Day 1: execute Evil Minion p2 (regression test: Cannibal SelfPoisoned vs Puzzlemaster
    // Poisoned tokens must never collide in base_ability_tokens across superposition worlds!).
    let d1 = game
        .day(|d| {
            d.mad(p6, Empath);
            d.gossip(p10, |_| true);
            d.execute(p2);
        })
        .unwrap();
    assert_eq!(d1.status, GameStatus::Ongoing);
    assert!(game.player(p7).is_alive().is_const_true());
}
