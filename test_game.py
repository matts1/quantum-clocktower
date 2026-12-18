from testutils import TestGame
import unittest
class GameTest(unittest.TestCase):
    def tearDown(self):
        import gc
        gc.collect()
    def test_collapse(self):
        game = TestGame(players = 12, bluffs = ["tea_lady"], auto_assign = False, update_timelines=True, damsel=False)
        # Damsel is out of play, so the outsider count requires there to be no baron.
        game.assert_false("starting_role(m1, baron)")
        # Since the damsel is not in play, we cannot have a baron, so we must have two outsiders.
        game.assert_true("outsider_count(2)")

        # Players can't be bluffs
        game.assert_false("starting_role(g1, tea_lady)")

        # The demon cannot be the baron.
        game.assert_false("starting_role(d, baron)")
        game.assert_maybe("starting_role(d, pukka)")

        # Clockmaker number must be 1 (demon adjacent to minions be default).
        game.assert_true("clockmaker_number(1, 1)")
        game.assert_false("clockmaker_number(1, 2)")
        game.assert_true("evil_neighbours(2, 1, 2)")
        game.assert_true("evil_neighbours(4, 1, 1)")
        game.assert_true("evil_neighbours(6, 1, 0)")
        game.assert_true("evil_neighbours(12, 1, 1)")

        game.run(night = [
            game.point("m2", "g5"),
            game.recieve_number("g1", 2)
        ])

        game.assert_role("d", "vortox")
        game.assert_role("m1", "mastermind")
        game.assert_roles("m2", ["poisoner", "da"])
        game.assert_roles("g1", ["clockmaker", "drunk", "empath", "mathematician"])

        game.run(execution = "g6", night = [
            game.point("m2", "g5"),
            game.point("d", "g6"),
            game.recieve_number("g1", 2),
            # There aren't enough roles that don't wake for no-one to wake.
            game.point("g2", "g1"),
        ])
        game.assert_roles("g1", ["empath", "mathematician"])

    def test_executions_and_deaths(self):
        game = TestGame(
            bluffs = ["tea_lady", "fool"]
        )
        
        game.run(night = [])
        game.run(execution = "mayor", night = [
            game.point("d", "gossip"),
        ])
        game.assert_true(f"dead(mayor, {game.day()})")
        game.assert_true(f"dead(gossip, {game.now()})")

    def test_clockmaker(self):
        game = TestGame(good = ["clockmaker"])
        
        # Cannot end night without receiving a number
        game.assert_rejects([])
        # The clockmaker cannot point at a player.
        game.assert_rejects([
            game.point("clockmaker", "tea_lady")
        ])
        
        # A 1 is an invalid number in a vortox game
        game.assert_rejects([
            game.recieve_number("clockmaker", 1),
        ])
        # 2 is an invalid number while sober and healthy
        game.assert_rejects([
            game.point("d", "tea_lady"),
            game.point("m1", "tea_lady"),
            game.recieve_number("clockmaker", 2),
        ])
        # The minion might be the poisoner so this is valid.
        game.assert_accepts([
            game.point("d", "tea_lady"),
            game.point("m1", "clockmaker"),
            game.recieve_number("clockmaker", 2),
        ])
        # If we're not droisoned we can't recieve the wrong number.
        game.assert_rejects([
            game.point("d", "tea_lady"),
            game.point("m1", "tea_lady"),
            game.recieve_number("clockmaker", 2),
        ])
        # We recieve the valid clockmaker number if we're not droisoned.
        game.run(night = [
            game.point("d", "tea_lady"),
            game.point("m1", "tea_lady"),
            game.recieve_number("clockmaker", 1),
        ])
        # The clockmaker cannot wake again
        game.assert_rejects([
            game.point("d", "gossip"),
            game.point("m1", "gossip"),
            game.recieve_number("clockmaker", 1),
        ])
        game.run(night = [
            game.point("d", "gossip"),
            game.point("m1", "gossip"),
        ])

    def test_pixie(self):
        game = TestGame(
            players = 8,
            demon = "pukka",
            good = ["pixie", "gossip", "mayor", "tea_lady", "damsel", "fool"],
            minions = ["poisoner"],
        )

        # Pixie must wake
        game.assert_rejects(night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "tea_lady"),
        ])

        # Pixie must recieve an in-play role
        game.assert_rejects(night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "tea_lady"),
            game.recieve_role("pixie", "empath"),
        ])
        # Pixie must recieve a townsfolk.
        game.assert_rejects(night = [
            game.point("poisoner", "pixie"),
            game.point("pukka", "tea_lady"),
            game.recieve_role("pixie", "damsel"),
        ])
        game.run(night = [
            game.point("poisoner", "pixie"),
            game.point("pukka", "tea_lady"),
            game.recieve_role("pixie", "empath"),
        ])
        # We *could* be linked to anyone since we're poisoned.
        game.assert_maybe("pixie_link(pixie, mayor, empath, 1)")
        game.assert_maybe("pixie_link(pixie, gossip, empath, 1)")

        # We cannot gain the ability if we were poisoned at the time we would otherwise gain it.
        game.assert_rejects(execution = "mayor", night = [
            game.point("poisoner", "pukka"),
            game.point("pukka", "tea_lady"),
            game.recieve_number("pixie", 1),
            game.mad("pixie", "empath")
        ])
        # We cannot recieve an empath number if we weren't mad as the empath.
        game.assert_rejects(execution = None, night = [
            game.point("poisoner", "pukka"),
            game.point("pukka", "tea_lady"),
            game.recieve_number("pixie", 1),
            game.mad("pixie", "clockmaker")
        ])

        # Can't recieve the wrong empath number.
        game.assert_rejects(execution = "mayor", night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "tea_lady"),
            game.mad("pixie", "empath"),
            game.recieve_number("pixie", 2),
        ])
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "tea_lady"),
            game.mad("pixie", "empath"),
            game.recieve_number("pixie", 1),
        ])

        game.run(execution = None, night = [
            game.point("poisoner", "damsel"),
            game.point("pukka", "gossip"),
        ])
        # Gain the ability while sober and healthy, then immediately become droisoned.
        game.run(execution = "mayor", night = [
            game.point("poisoner", "pixie"),
            game.point("pukka", "gossip"),
            game.mad("pixie", "empath"),
            game.recieve_number("pixie", 2),
        ])
        game.assert_true("pixie_link(pixie, mayor, empath, 1)")
        game.assert_false("pixie_link(pixie, gossip, empath, 1)")

    def test_empath(self):
        game = TestGame(
            players = 7, 
            demon = "pukka", 
            good = ["empath"], 
            minions = ["poisoner"], 
            auto_assign = True,
            order = ["empath", "mayor", "poisoner", "gossip", "fool", "tea_lady", "pukka"]
        )
        
        # Empath is sober, must recieve a 1
        game.assert_rejects(night = [
            game.point("poisoner", "fool"),
            game.point("pukka", "gossip"),
            game.recieve_number("empath", 0)
        ])
        game.run(night = [
            game.point("poisoner", "fool"),
            game.point("pukka", "gossip"),
            game.recieve_number("empath", 1)
        ])

        # Empath is sober, must recieve a 2 after neighbours change.
        game.assert_rejects(execution = "mayor", night = [
            game.point("poisoner", "pukka"),
            game.point("pukka", "fool"),
            game.recieve_number("empath", 1)
        ])
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "pukka"),
            game.point("pukka", "fool"),
            game.recieve_number("empath", 2)
        ])
        
        # Droisoned empath may recieve a wrong number.
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "empath"),
            game.point("pukka", "fool"),
            game.recieve_number("empath", 0)
        ])

    def test_mathematician(self):
        # Basic droisoning (wrong info vs true info while poisoned) and non-info failure (Fool/Gossip).
        game = TestGame(
            players = 8,
            demon = "lleech",
            good = ["mathematician", "empath", "clockmaker", "fool", "gossip", "damsel"],
            minions = ["poisoner"],
            order = ["lleech", "poisoner", "empath", "mathematician", "clockmaker", "fool", "gossip", "damsel"],
        )
        # Night 1: empath (between poisoner & math -> 1), clockmaker (1).
        # Poisoned empath getting TRUE info (1) -> mathematician learns 0, not 1.
        game.assert_rejects(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "empath"),
            game.recieve_number("empath", 1),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("mathematician", 1),
        ])
        game.assert_accepts(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "empath"),
            game.recieve_number("empath", 1),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("mathematician", 0),
        ])
        # Poisoned empath getting FALSE info (0) -> mathematician learns 1, not 0.
        game.assert_rejects(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "empath"),
            game.recieve_number("empath", 0),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("mathematician", 0),
        ])
        game.run(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "empath"),
            game.recieve_number("empath", 0),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("mathematician", 1),
        ])

        # Night 2: Poisoned fool dies to lleech (1 abnormal) -> math learns 1; sober math cannot learn 0.
        game.assert_rejects(night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "fool"),
            game.recieve_number("empath", 1),
            game.recieve_number("mathematician", 0),
        ])
        game.assert_accepts(night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "fool"),
            game.recieve_number("empath", 1),
            game.recieve_number("mathematician", 1),
        ])

        # Night 2: Poisoned gossip makes true statement (fails to kill -> 1 abnormal).
        game.assert_accepts(
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "gossip"),
                game.point("lleech", "lleech"),
                game.recieve_number("empath", 1),
                game.recieve_number("mathematician", 1),
            ],
        )

        # Night 2: Sober fool survives execution (normal protection -> 0 abnormal).
        game.assert_accepts(
            execution = "fool",
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("lleech", "lleech"),
                game.recieve_number("empath", 1),
                game.recieve_number("mathematician", 0),
            ],
        )

        # Official Drunk jinx: Drunk Empath receiving false info counts as 1; true info counts as 0.
        drunk_game = TestGame(
            players = 6,
            demon = "lleech",
            good = ["mathematician", "drunk"],
            minions = ["mastermind"],
            order = ["lleech", "mastermind", "drunk", "mathematician", "mayor", "gossip"],
        )
        drunk_game.assert_accepts(night = [
            drunk_game.point("lleech", "mayor"),
            ":- not drunk_token(empath).",
            drunk_game.recieve_number("drunk", 0),
            drunk_game.recieve_number("mathematician", 1),
        ])
        drunk_game.assert_rejects(night = [
            drunk_game.point("lleech", "mayor"),
            ":- not drunk_token(empath).",
            drunk_game.recieve_number("drunk", 0),
            drunk_game.recieve_number("mathematician", 0),
        ])
        drunk_game.assert_accepts(night = [
            drunk_game.point("lleech", "mayor"),
            ":- not drunk_token(empath).",
            drunk_game.recieve_number("drunk", 1),
            drunk_game.recieve_number("mathematician", 0),
        ])

        # Under Vortox, Empath getting false info counts as 1 abnormal, so the Mathematician
        # (also affected by Vortox) cannot receive the true count 1.
        vortox_game = TestGame(
            players = 7,
            demon = "vortox",
            good = ["mathematician", "empath"],
            minions = ["mastermind"],
            order = ["vortox", "mastermind", "empath", "mathematician", "mayor", "gossip", "fool"],
        )
        vortox_game.assert_rejects(night = [
            vortox_game.recieve_number("empath", 0),
            vortox_game.recieve_number("mathematician", 1),
        ])
        vortox_game.assert_accepts(night = [
            vortox_game.recieve_number("empath", 0),
            vortox_game.recieve_number("mathematician", 0),
        ])

    def test_gambler(self):
        game = TestGame(
            demon = "vortox",
            good = ["gambler", "fool", "tea_lady", "mayor", "gossip"],
            minions = ["poisoner"]
        )
        
        # Gambler cannot wake night 1
        game.assert_rejects(night = [
            game.point("poisoner", "mayor"),
            game.gamble("gambler", "mayor", "mayor")
        ])
        game.run(night = [
            game.point("poisoner", "mayor"),
        ])
        
        # Gambler survives if they guess correctly.
        game.assert_accepts(execution = "fool", night = [
            game.point("poisoner", "mayor"),
            game.gamble("gambler", "mayor", "mayor"),
            game.point("vortox", "fool"),
            game.is_alive("gambler"),
        ])
        # Gambler dies if they guess wrong
        game.assert_accepts(execution = "fool", night = [
            game.point("poisoner", "mayor"),
            game.gamble("gambler", "mayor", "gossip"),
            game.point("vortox", "fool"),
            game.is_dead("gambler"),
        ])
        # Poisoned gambler doesn't die
        game.assert_accepts(execution = "fool", night = [
            game.point("poisoner", "gambler"),
            game.gamble("gambler", "mayor", "gossip"),
            game.point("vortox", "fool"),
            game.is_alive("gambler"),
        ])


    def test_undertaker(self):
        game = TestGame(
            players = 7, 
            demon = "pukka", 
            good = ["undertaker", "fool", "mayor", "gossip", "tea_lady"], 
            minions = ["poisoner"], 
        )
        
        # Undertaker does not wake on first night.
        game.assert_rejects(night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "tea_lady"),
            game.recieve_role("undertaker", "mayor")
        ])
        game.run(night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "mayor")
        ])
        
        # Fool was executed but did not die. Undertaker cannot wake.
        game.assert_rejects(execution = "fool", night = [
            game.point("poisoner", "tea_lady"),
            game.point("pukka", "tea_lady"),
            game.recieve_role("undertaker", "fool")
        ])
        # Undertaker cannot recieve wrong info
        game.assert_rejects(execution = "mayor", night = [
            game.point("poisoner", "fool"),
            game.point("pukka", "gossip"),
            game.recieve_role("undertaker", "fool")
        ])
        # Unless they're poisoned
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "undertaker"),
            game.point("pukka", "gossip"),
            game.recieve_role("undertaker", "fool")
        ])
        game.run(execution = "mayor", night = [
            game.point("poisoner", "fool"),
            game.point("pukka", "gossip"),
            game.recieve_role("undertaker", "mayor")
        ])

        # Cannot wake if no-one was executed.
        game.assert_rejects(execution = None, night = [
            game.point("poisoner", "fool"),
            game.point("pukka", "gossip"),
            game.recieve_role("undertaker", "mayor")
        ])

    def test_monk(self):
        game = TestGame(demon = "vortox", good = ["monk", "empath", "fool"])
        correct_empath = 0
        wrong_empath = 1

        # The empath cannot recieve true info
        game.assert_rejects([
            game.recieve_number("empath", correct_empath)
        ])
        game.run(night = [
            game.recieve_number("empath", wrong_empath)
        ])
 
       # The monk-protected player must recieve true info and must live
        game.assert_rejects(execution = "fool", night = [
            game.point("monk", "empath"),
            game.point("vortox", "empath"),
            game.recieve_number("empath", wrong_empath)
        ])
        game.run(execution = "fool", night = [
            game.point("monk", "empath"),
            game.point("vortox", "empath"),
            game.recieve_number("empath", correct_empath)
        ])
        game.assert_true(f"alive(empath, {game.now()})")
        # If the monk is killed, the empath is no longer protected from false info.
        game.assert_rejects(execution = "mayor", night = [
            game.point("monk", "empath"),
            game.point("vortox", "monk"),
            game.recieve_number("empath", correct_empath)
        ])
        game.run(execution = "mayor", night = [
            game.point("monk", "empath"),
            game.point("vortox", "monk"),
            game.recieve_number("empath", wrong_empath)
        ])

    def test_lycanthrope(self):
        game = TestGame(
            players = 8,
            demon = "vortox",
            good = ["lycanthrope", "gossip", "mayor", "clockmaker", "fool", "damsel"],
            minions = ["poisoner"]
        )
        game.run(night = [
            game.point("poisoner", "mayor"),
            game.recieve_number("clockmaker", 9),
        ])

        # Lycanthrope works as expected
        game.run(execution = "gossip", night = [
            game.point("poisoner", "mayor"),
            game.point("lycanthrope", "mayor"),
            game.point("vortox", "clockmaker"),
        ])
        game.assert_true(game.is_dead("mayor"))
        game.assert_true(game.is_alive("clockmaker"))

        # Reject picking dead player (mayor)
        game.assert_rejects(execution = "mayor", night = [
            game.point("poisoner", "clockmaker"),
            game.point("lycanthrope", "mayor"),
            game.point("vortox", "clockmaker"),
        ])

        # Picking evil players doesn't protect anyone
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "mayor"),
            game.point("lycanthrope", "poisoner"),
            game.point("vortox", "clockmaker"),
            game.is_dead("clockmaker"),
            game.is_alive("poisoner")
        ])

        # When poisoned, doesn't work.
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "lycanthrope"),
            game.point("lycanthrope", "damsel"),
            game.point("vortox", "clockmaker"),
            game.is_alive("damsel"),
            game.is_dead("clockmaker")
        ])

        # When you target a player who doesn't die, it doesn't save anyone
        game.assert_accepts(execution = "mayor", night = [
            game.point("poisoner", "mayor"),
            game.point("lycanthrope", "fool"),
            game.point("vortox", "clockmaker"),
            game.is_alive("fool"),
            game.is_dead("clockmaker"),
            f":- has_ability(fool, fool, {game.now()}, 8)."
        ])

        # Picking yourself saves people
        game.run(execution = "mayor", night = [
            game.point("poisoner", "mayor"),
            game.point("lycanthrope", "lycanthrope"),
            game.point("vortox", "clockmaker"),
        ])
        game.assert_true(game.is_dead("lycanthrope"))
        game.assert_true(game.is_alive("clockmaker"))

    def test_gossip(self):
        game = TestGame(
            players = 8,
            demon = "lleech",
            good = ["gossip", "lycanthrope", "clockmaker", "monk", "undertaker", "damsel"],
            minions = ["poisoner"],
        )
        # Cannot gossip on Night 1 (no Day 1).
        game.assert_rejects(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "gossip"),
            game.recieve_number("clockmaker", 1),
            game.gossip("gossip", True),
        ])
        # Poisoner poisons Gossip on Night 1 (so Gossip is poisoned during Day 2).
        game.run(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "gossip"),
            game.recieve_number("clockmaker", 1),
        ])

        # Non-Gossip cannot gossip.
        game.assert_rejects(
            day = [game.gossip("clockmaker", False)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "lleech"),
            ],
        )

        # False gossip kills no one.
        game.assert_rejects(
            day = [game.gossip("gossip", False)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "lleech"),
                f":- not 1 {{ dead(P, {game.now()}) : player(P) }}.",
            ],
        )

        # True gossip made while poisoned during Day 2 still kills when sober on Night 2,
        # and must target an alive player (so cannot pick the already-dead executee).
        game.assert_rejects(
            execution = "undertaker",
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "undertaker"),
                f":- 2 {{ dead(P, {game.now()}) : player(P) }}.",
                # Exclude gossip picking the immortal Lleech.
                f":- gossip_kill(gossip, lleech, {game.now()}, 6).",
            ],
        )
        game.assert_accepts(
            execution = "undertaker",
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "undertaker"),
                game.is_dead("clockmaker"),
            ],
        )

        # True gossip does not kill if Gossip is poisoned on Night 2.
        game.assert_rejects(
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "gossip"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "lleech"),
                f":- not 1 {{ dead(P, {game.now()}) : player(P) }}.",
            ],
        )

        # True gossip does not kill if Gossip is killed before Gossip's night order (e.g. by Demon).
        game.assert_rejects(
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "gossip"),
                f":- not 2 {{ dead(P, {game.now()}) : player(P) }}.",
            ],
        )

        # True gossip does not kill a second player when Lycanthrope already killed a good player.
        game.assert_rejects(
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "clockmaker"),
                game.point("lleech", "lleech"),
                f":- not 2 {{ dead(P, {game.now()}) : player(P) }}.",
            ],
        )

        # Gossip executed on Day 2 (after speaking) does not kill, and cannot gossip on Day 3.
        game.run(
            execution = "gossip",
            day = [game.gossip("gossip", True)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "lleech"),
                game.recieve_role("undertaker", "gossip"),
            ],
        )
        game.assert_true(f"alive(clockmaker, {game.day()})")
        game.assert_rejects(
            day = [game.gossip("gossip", False)],
            night = [
                game.point("poisoner", "clockmaker"),
                game.point("monk", "damsel"),
                game.point("lycanthrope", "poisoner"),
                game.point("lleech", "lleech"),
            ],
        )

    def test_fool(self):
        game = TestGame(
            good = ["fool", "tea_lady", "mayor", "gossip"],
            minions = ["poisoner"],
        )

        game.run(night = [
            game.point("poisoner", "mayor")
        ])
        game.assert_true(f"alive(fool, {game.now()})")

        # Tea lady protected
        game.run(execution = "fool", night = [
            game.point("poisoner", "tea_lady"),
            game.point("d", "tea_lady"),
        ])
        game.assert_true(f"alive(fool, {game.now()})")

        # Fool must survive 
        game.assert_accepts(execution = "fool", night = [
            game.point("poisoner", "tea_lady"),
            game.point("d", "tea_lady"),
            game.is_alive("fool"),
        ])
        # Fool stays alive when not targeted.
        game.assert_accepts(execution = "tea_lady", night = [
            game.point("poisoner", "tea_lady"),
            game.point("d", "tea_lady"),
            game.is_alive("fool"),
        ])
 
        # Fool must die if you target them twice.
        game.assert_accepts(execution = "fool", night = [
            game.point("poisoner", "tea_lady"),
            game.point("d", "fool"),
            game.is_dead("fool"),
        ])

    def test_tea_lady(self):
        game = TestGame(
            good = ["fool", "tea_lady", "gossip", "mayor"],
            order = ["d", "fool", "m1", "tea_lady", "gossip", "mayor"]
        )
        game.run(night = [])

        # We don't protect evil neighbours
        game.run(execution = "m1", night = [
            # Saved!
            game.point("d", "gossip"),
        ])
        game.assert_true(f"dead(m1, {game.day()}).")
        game.assert_true(f"alive(gossip, {game.day()}).")

    def test_mayor(self):
        game = TestGame(
            players = 8,
        demon = "lleech",
        good = ["mayor", "monk", "tea_lady", "fool", "lycanthrope", "damsel"],
            minions = ["poisoner"]
        )
        game.run(night = [
            game.point("poisoner", "mayor"),
            game.point("lleech", "damsel"),
        ])

        # Droisoned mayor must die
        game.assert_rejects(execution = "tea_lady", night = [
            game.point("poisoner", "mayor"),
            game.point("lleech", "mayor"),
            game.point("monk", "lleech"),
            game.point("lycanthrope", "poisoner"),
            game.is_alive('mayor')
        ])

        # mayor doesn't bounce if they wouldn't have died
        game.assert_rejects(execution = "monk", night = [
            game.point("poisoner", "mayor"),
            game.point("lleech", "mayor"),
            game.point("monk", "damsel"),
            game.point("lycanthrope", "poisoner"),
            f":- not 2 {{ dead(P, {game.now()}) : player(P) }}."
        ])

        game.run(execution = "tea_lady", night = [
            game.point("poisoner", "tea_lady"),
            game.point("monk", "damsel"),
            game.point("lleech", "mayor"),
            game.point("lycanthrope", "poisoner"),
        ])

        # Allowed to not bounce
        game.assert_maybe(game.is_alive("mayor"))
        # Allowed to bounce to a monk protected damsel
        game.assert_true(game.is_alive("damsel"))
        game.assert_maybe(game.is_alive("poisoner"))
        # fool can be spent but cannot be dead
        game.assert_true(game.is_alive("fool"))

        # Sober mayor can bounce a Lycanthrope kill
        game.run(execution = "monk", night = [
            game.point("poisoner", "tea_lady"),
            game.point("lycanthrope", "mayor"),
            game.point("lleech", "poisoner"),
        ])
        game.assert_maybe(game.is_alive("mayor"))

        # Execute fool. Lycan doesn't wake, locking them in as the mayor bounce.
        game.run(execution = "fool", night = [
            game.point("lleech", "lycanthrope"),
        ])
        game.run(execution = "fool", night = [
            game.point("lleech", "lycanthrope"),
        ])

        # Now in final 3 of lleech, damsel (host), and mayor.
        game.assert_true(f"living_players({game.now()}, 0, 3).")
        game.assert_accepts(execution = None, allow_game_end = True, day = [game.good_wins()])
        game.assert_accepts(execution = "damsel", allow_game_end = True, day = [game.good_wins()])
        game.assert_rejects(execution = "lleech", allow_game_end = True, day = [game.good_wins()])

    def test_cannibal(self):
        game = TestGame(
            players = 8,
            demon = "lleech",
            good = ["cannibal", "empath", "undertaker", "fool", "gossip", "damsel"],
            minions = ["poisoner"],
            order = ["lleech", "cannibal", "gossip", "empath", "undertaker", "fool", "damsel", "poisoner"],
        )
        # Night 1: cannibal doesn't wake; empath sits between gossip and undertaker (0 evil).
        game.assert_rejects(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "gossip"),
            game.recieve_number("empath", 0),
            game.recieve_number("cannibal", 1),
        ])
        game.run(night = [
            game.point("lleech", "damsel"),
            game.point("poisoner", "gossip"),
            game.recieve_number("empath", 0),
        ])

        # Executing the Fool (who survives) does not grant the Cannibal an ability.
        game.assert_rejects(execution = "fool", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_number("empath", 0),
            game.is_dead("fool"),
        ])

        # Execute Empath -> Cannibal gains Empath (neighbors lleech and gossip -> 1 evil).
        game.assert_rejects(execution = "empath", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "empath"),
        ])
        game.assert_rejects(execution = "empath", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "empath"),
            game.recieve_number("cannibal", 0),
        ])
        game.run(execution = "empath", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "empath"),
            game.recieve_number("cannibal", 1),
        ])

        # No execution on Day 3 -> Cannibal keeps Empath ability.
        game.assert_rejects(execution = None, night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
        ])
        game.assert_accepts(execution = None, night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_number("cannibal", 1),
        ])

        # Executing already-dead Empath again does not wake Undertaker; Cannibal keeps Empath.
        game.assert_rejects(execution = "empath", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "empath"),
            game.recieve_number("cannibal", 1),
        ])
        game.assert_accepts(execution = "empath", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_number("cannibal", 1),
        ])

        # Execute Undertaker -> Cannibal gains Undertaker and learns undertaker.
        game.assert_rejects(execution = "undertaker", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_role("cannibal", "gossip"),
        ])
        game.assert_accepts(execution = "undertaker", night = [
            game.point("poisoner", "gossip"),
            game.point("lleech", "lleech"),
            game.recieve_role("cannibal", "undertaker"),
        ])

        # Execute evil Poisoner -> Cannibal is poisoned until a good player dies by execution.
        # Can stay asleep (pretending passive Townsfolk) or fake-point as Monk without protecting.
        game.assert_accepts(execution = "poisoner", night = [
            game.point("cannibal", "gossip"),
            game.point("lleech", "gossip"),
            game.recieve_role("undertaker", "poisoner"),
            game.is_dead("gossip"),
        ])
        game.assert_rejects(execution = "poisoner", night = [
            game.point("cannibal", "gossip"),
            game.point("lleech", "gossip"),
            game.recieve_role("undertaker", "poisoner"),
            game.is_alive("gossip"),
        ])
        game.run(execution = "poisoner", night = [
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "poisoner"),
        ])
        game.assert_true(f"droisoned(cannibal, {game.day()})")

        # No execution on Day 4 -> Cannibal remains poisoned.
        game.run(execution = None, night = [
            game.point("lleech", "lleech"),
        ])
        game.assert_true(f"droisoned(cannibal, {game.day()})")

        # Execute good Gossip -> Cannibal is cured and gains Gossip (no longer wakes as Empath).
        game.assert_rejects(execution = "gossip", night = [
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "gossip"),
            game.recieve_number("cannibal", 1),
        ])
        game.run(execution = "gossip", night = [
            game.point("lleech", "lleech"),
            game.recieve_role("undertaker", "gossip"),
        ])
        game.assert_false(f"droisoned(cannibal, {game.day()})")

    def test_damsel(self):
        game = TestGame(
            players = 6,
            demon = "vortox",
            good = ["damsel"],
            minions = ["poisoner"]
        )
        game.run(night = [
            game.point("poisoner", "damsel"),
        ])

        # Poisoned damsel cannot be guessed successfully
        game.assert_accepts(execution = "gossip", day = [
            game.damsel_guess("poisoner", "damsel"),
        ])
        game.run(execution = "gossip", day =  [
            game.damsel_guess("vortox", "damsel"),
            game.damsel_guess("gossip", "damsel")
        ], night = [
            game.point("poisoner", "gossip"),
            game.point("vortox", "gossip"),
        ])
        game.assert_accepts(execution = "poisoner", allow_game_end = True, day = [
            game.damsel_guess("poisoner", "damsel"),
            game.evil_wins(),
        ])

    def test_drunk(self):
        game = TestGame(
            players = 6,
            demon = "vortox",
            good = ["drunk", "cannibal"],
            bluffs = ["mathematician"],
            order = ["vortox", "m1", "mayor", "gossip", "cannibal", "drunk"],
        )
        # The drunk token can't be in the bag
        game.assert_false("drunk_token(gossip)")
        # The drunk token can't be a bluff
        game.assert_false("drunk_token(mathematician)")

        # The Drunk's correct Empath number is 1 (neighbor vortox is evil).
        # Under Vortox, a Townsfolk Empath could not receive 1 (true info),
        # but the Drunk Empath (an Outsider) can because they are not Vortox-restricted.
        game.assert_accepts(night = [
            ":- not drunk_token(empath).",
            game.recieve_number("drunk", 1),
        ])

        # They can also receive any other number (e.g. 0) because they are droisoned.
        game.run(night = [
            game.recieve_number("drunk", 0)
        ])
        game.assert_accepts(execution = "drunk", night = [
            game.point("vortox", "drunk"),
            game.recieve_role("cannibal", "damsel"),
        ])
        game.assert_accepts(execution = "drunk", night = [
            game.point("vortox", "drunk"),
            game.recieve_number("cannibal", 0),
        ])
        game.assert_rejects(execution = "drunk", night = [
            # Although the cannibal can have any drunk ability, they may not have *multiple*
            game.point("vortox", "drunk"),
            game.recieve_number("cannibal", 0),
            game.recieve_role("cannibal", "damsel"),
        ])
        game.run(execution = "drunk", night = [
            game.point("vortox", "drunk"),
            game.recieve_number("cannibal", 1),
        ])
        game.assert_accepts(execution = "drunk", night = [
            game.point("vortox", "drunk"),
            game.recieve_number("cannibal", 0),
        ])
        # Executing already-dead drunk doesn't kill again, so Cannibal retains Drunk and
        # picks a fresh fake ability (e.g. Pixie -> Townsfolk), not Undertaker -> damsel.
        game.assert_rejects(execution = "drunk", night = [
            game.point("vortox", "drunk"),
            game.recieve_role("cannibal", "damsel"),
        ])
        game.assert_accepts(execution = "drunk", night = [
            game.point("vortox", "drunk"),
            game.recieve_role("cannibal", "empath"),
        ])

    def test_puzzlemaster(self):
        game = TestGame(
            players = 8,
            demon = "lleech",
            good = ["puzzlemaster", "clockmaker", "tea_lady", "mayor", "gossip"],
            minions = ["poisoner"]
        )
        game.run(night = [
            game.point("lleech", "tea_lady"),
            game.point("poisoner", "tea_lady"),
            game.recieve_number("clockmaker", 2)
        ])
        # To have gotten wrong info, clockmaker must be the puzzle-drunk.
        game.assert_true("puzzle_drunk(clockmaker, puzzlemaster, 1)")
        
        night = [
            game.point("lleech", "lleech"),
            game.point("poisoner", "tea_lady"),
        ]
        # A different player cannot puzzle-guess even if it would be valid.
        game.assert_rejects(
            day = [game.puzzle_guess("gossip", "clockmaker", "puzzlemaster")],
            night = night,
        )
        # Puzzle-guess correctly, you must learn the demon
        game.assert_rejects(
            day = [game.puzzle_guess("puzzlemaster", "clockmaker", "tea_lady")],
            night = night,
        )
        game.assert_accepts(
            day = [game.puzzle_guess("puzzlemaster", "clockmaker", "lleech")],
            night = night,
        )

        # Puzzle-guess wrongly, you cannot learn the demon
        game.assert_accepts(
            day = [game.puzzle_guess("puzzlemaster", "mayor", "tea_lady")],
            night = night,
        )
        game.assert_rejects(
            day = [game.puzzle_guess("puzzlemaster", "mayor", "lleech")],
            night = night,
        )

        game.run(night = [
            game.point("lleech", "lleech"),
            game.point("poisoner", "puzzlemaster"),
        ])
        # Now we're poisoned we can make an invalid puzzle-guess
        game.assert_accepts(
            day = [game.puzzle_guess("puzzlemaster", "mayor", "lleech")],
            night = [
                game.point("lleech", "lleech"),
                game.point("poisoner", "tea_lady"),
            ],
        )

        # Cannot make two guesses on the same day.
        game.assert_rejects(
            day = [
                game.puzzle_guess("puzzlemaster", "mayor", "tea_lady"),
                game.puzzle_guess("puzzlemaster", "clockmaker", "lleech"),
            ],
            night = [
                game.point("lleech", "lleech"),
                game.point("poisoner", "tea_lady"),
            ],
        )

        # Using the guess while poisoned still spends it, and the puzzle-drunk stays drunk.
        game.run(
            day = [game.puzzle_guess("puzzlemaster", "mayor", "lleech")],
            night = [
                game.point("lleech", "lleech"),
                game.point("poisoner", "tea_lady"),
            ],
        )
        game.assert_true(f"droisoned(clockmaker, {game.day()})")
        game.assert_rejects(
            day = [game.puzzle_guess("puzzlemaster", "clockmaker", "lleech")],
            night = [
                game.point("lleech", "lleech"),
                game.point("poisoner", "tea_lady"),
            ],
        )

    def test_barber(self):
        game = TestGame(
            players = 8,
            demon = "lleech",
            good = ["barber", "clockmaker", "empath", "gossip", "fool", "mayor"],
            minions = ["poisoner"],
            order = ["lleech", "poisoner", "clockmaker", "gossip", "empath", "barber", "fool", "mayor"],
        )
        # Cannot swap on Night 1.
        game.assert_rejects(night = [
            game.point("lleech", "gossip"),
            game.point("poisoner", "fool"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 0),
            game.barber_swap("lleech", "clockmaker", "empath"),
        ])
        # Night 1: clockmaker learns 1, empath (between gossip & barber) learns 0.
        game.run(night = [
            game.point("lleech", "gossip"),
            game.point("poisoner", "fool"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 0),
        ])

        # Cannot swap if the Barber did not die.
        game.assert_rejects(night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "lleech"),
            game.barber_swap("lleech", "clockmaker", "empath"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 1),
        ])

        # Cannot swap if the Barber died while poisoned.
        game.assert_rejects(night = [
            game.point("poisoner", "barber"),
            game.point("lleech", "barber"),
            game.barber_swap("lleech", "clockmaker", "empath"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 1),
        ])

        # Barber killed at night: non-Demon cannot swap, and cannot swap a player with themself.
        game.assert_rejects(night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "barber"),
            game.barber_swap("poisoner", "clockmaker", "empath"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 1),
        ])
        game.assert_rejects(night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "barber"),
            game.barber_swap("lleech", "clockmaker", "clockmaker"),
            game.recieve_number("empath", 0),
        ])
        game.assert_accepts(night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "barber"),
            game.barber_swap("lleech", "clockmaker", "empath"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 1),
        ])

        # Demon may choose not to swap when Barber dies.
        game.assert_accepts(execution = "barber", night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "lleech"),
            game.recieve_number("empath", 0),
        ])

        # Swapping clockmaker and empath when Barber dies by execution (even while Demon is poisoned):
        # former clockmaker becomes empath (next to poisoner -> 1), former empath becomes fresh clockmaker (1).
        game.assert_accepts(execution = "barber", night = [
            game.point("poisoner", "lleech"),
            game.point("lleech", "mayor"),
            game.barber_swap("lleech", "clockmaker", "empath"),
            game.recieve_number("clockmaker", 1),
            game.recieve_number("empath", 1),
        ])

        # Demon swapping with the dead Barber kills the only Demon and wins for good.
        game.assert_rejects(execution = "barber", night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "lleech"),
            game.barber_swap("lleech", "lleech", "barber"),
            game.recieve_number("empath", 0),
        ])
        game.assert_accepts(execution = "barber", allow_game_end = True, night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "lleech"),
            game.barber_swap("lleech", "lleech", "barber"),
            game.recieve_number("empath", 0),
            game.good_wins(),
        ])

        # Demon swapping with Poisoner on Barber's execution: roles swap, alignments stay,
        # and the Barber cannot trigger a swap again on the following night.
        game.run(execution = "barber", night = [
            game.point("poisoner", "fool"),
            game.point("lleech", "lleech"),
            game.barber_swap("lleech", "lleech", "poisoner"),
            game.recieve_number("empath", 0),
        ])
        game.assert_true(f"role(lleech, poisoner, {game.day()})")
        game.assert_true(f"role(poisoner, lleech, {game.day()})")
        # Former lleech no longer poisons old host gossip.
        game.assert_false(f"droisoned(gossip, {game.day()})")
        # Cannot swap on Night 3.
        game.assert_rejects(night = [
            game.point("lleech", "fool"),
            game.point("poisoner", "mayor"),
            game.barber_swap("poisoner", "clockmaker", "empath"),
            game.recieve_number("empath", 0),
        ])

    def test_poisoner(self):
        game = TestGame(minions = ["poisoner"], good = ["empath"])

        # Seating: empath's neighbors are poisoner (evil Minion) and g1 (good Townsfolk).
        # So evil neighbors = 1. Empath correct number is 1.
        # Poisoner poisons Empath.
        game.run(night = [
            game.point("poisoner", "empath"),
            game.recieve_number("empath", 2)
        ])

        # Verify Empath is droisoned at day 2
        game.assert_true(f"droisoned(empath, {game.day()})")

    def test_da(self):
        game = TestGame(demon = "vortox", minions = ["da"])

        # DA protects d (the Vortox demon) on Night 1
        game.run(night = [
            game.point("da", "vortox")
        ])

        # Vortox survives execution on Day 2 (hypothetically)
        game.assert_rejects(execution = "vortox", day = [f"dead(vortox, {game.day()})."])

        # DA cannot pick the same player twice in a row on Night 2
        game.assert_rejects(execution = "vortox", night = [
            game.point("vortox", "tea_lady"),
            game.point("da", "vortox")
        ])

        # DA cannot protect a dead player (mayor is executed on Day 2)
        game.assert_rejects(execution = "mayor", night = [
            game.point("vortox", "tea_lady"),
            game.point("da", "mayor")
        ])

        # DA can pick tea lady because they still live for now. We progress the game with mayor executed.
        game.run(execution = "mayor", night = [
            game.point("vortox", "tea_lady"),
            game.point("da", "tea_lady")
        ])
        

    def test_baron(self):
        game_baron = TestGame(
            players = 7,
            demon = "vortox",
            minions = ["baron"],
            good = ["damsel", "barber", "mayor", "gossip", "undertaker"],
        )
        game_baron.assert_true("outsider_count(2)")

        game_no_baron = TestGame(
            players = 7,
            demon = "vortox",
            minions = ["mastermind"],
            good = ["mayor", "gossip", "undertaker", "cannibal", "fool"],
        )
        game_no_baron.assert_true("outsider_count(0)")

        game_5 = TestGame(
            players = 5,
            demon = "vortox",
            minions = ["mastermind"],
            good = ["mayor", "gossip", "fool"],
        )
        game_5.assert_true("outsider_count(0)")
        game_5.assert_true("minion_count(1)")

        game_6_baron = TestGame(
            players = 6,
            demon = "vortox",
            minions = ["baron"],
            good = ["damsel", "barber", "puzzlemaster", "mayor"],
        )
        game_6_baron.assert_true("outsider_count(3)")
        game_6_baron.assert_true("minion_count(1)")

    def test_mastermind(self):
        # 6 player games so we can ensure no good players wake
        game = TestGame(
            players = 6,
            demon = "vortox",
            minions = ["mastermind"],
            good = ["damsel", "tea_lady"],
        )
        game.run(night = [])
        # Vortox is dead, can't point at a player.
        game.assert_rejects(execution = "vortox", night = [game.point("vortox", "gossip")])
        game.run(execution = "vortox", night = [])
        game.assert_accepts(execution = None, allow_game_end = True, day = [game.good_wins()])
        game.assert_accepts(execution = "vortox", allow_game_end = True, day = [game.good_wins()])
        game.assert_accepts(execution = "mastermind", allow_game_end = True, day = [game.good_wins()])
        game.assert_accepts(execution = "tea_lady", allow_game_end = True, day = [game.evil_wins()])

    def test_pukka(self):
        game = TestGame(demon = "pukka", good = ["empath", "monk", "fool"])
        
        # Night 1: Pukka points at empath. Empath is poisoned.
        game.run(night = [
            game.point("pukka", "empath"),
            game.recieve_number("empath", 2)
        ])
        game.assert_true(f"droisoned(empath, {game.day()})")
        
        # Night 2: Monk protects empath. Pukka points at fool.
        # Empath should survive because of Monk protection, and their poison should wear off.
        game.run(night = [
            game.point("monk", "empath"),
            game.point("pukka", "fool"),
            # Empath must recieve a valid number because they're monk protected.
            game.recieve_number("empath", 0)
        ])
        game.assert_true(f"alive(empath, {game.day()})")
        game.assert_false(f"droisoned(empath, {game.day()})")
 
        # Empath is monk protected so never pukka poisoned.
        # Fool dies because they were droisoned.
        game.assert_true(f"droisoned(fool, {game.day()})")
        game.run(night = [
            game.point("monk", "empath"),
            game.point("pukka", "empath"),
            game.recieve_number("empath", 0)
        ])
        game.assert_true(f"dead(fool, {game.day()})")
        game.assert_false(f"droisoned(fool, {game.day()})")
        game.assert_false(f"droisoned(empath, {game.day()})")

    def test_vortox(self):
        game = TestGame(demon = "vortox", good = ["clockmaker", "undertaker"])

        # Correct clockmaker distance is 1
        game.assert_rejects([
            game.recieve_number("clockmaker", 1)
        ])
        game.run(night = [
            game.recieve_number("clockmaker", 2)
        ])
        
        # Turn 2 Day: Execute mayor today.
        # Turn 2 Night: Undertaker wakes. Under Vortox, they must learn a wrong role.
        game.assert_rejects(execution = "mayor", night = [
            game.recieve_role("undertaker", "mayor")
        ])
        game.assert_accepts(execution = "mayor", night = [
            game.point("vortox", "gossip"),
            game.recieve_role("undertaker", "fool")
        ])
        # Skipping execution under an active Vortox ends the game with an evil victory.
        game.assert_rejects(execution = None, day = [])
        game.assert_accepts(execution = None, allow_game_end = True, day = [game.evil_wins()])
        # Executing a surviving player (Fool) still counts as an execution.
        game.assert_accepts(execution = "fool", night = [
            game.point("vortox", "gossip"),
            game.is_alive("fool"),
        ])

        game.run(execution = "mayor", night = [
            game.point("vortox", "gossip"),
            game.recieve_role("undertaker", "fool")
        ])
        game.assert_true(f"dead(gossip, {game.now()})")
        # Executing an already-dead player also counts as an execution (and doesn't wake Undertaker).
        game.assert_accepts(execution = "mayor", night = [
            game.point("vortox", "mayor"),
        ])

        # A poisoned Vortox does not win when no one is executed.
        poisoned_game = TestGame(players = 6, demon = "vortox", minions = ["poisoner"], good = ["damsel"])
        poisoned_game.run(night = [poisoned_game.point("poisoner", "vortox")])
        poisoned_game.assert_accepts(execution = None, day = [])

    def test_lleech(self):
        # 6 players so we can have all good players not wake.
        game = TestGame(players = 6, demon = "lleech", minions = ["poisoner"], good = ["damsel"])

        game.run(night = [
            game.point("lleech", "gossip"),
            game.point("poisoner", "fool")
        ])
        game.assert_true(f"droisoned(gossip, {game.day()})")

        # This should be rejected because executing the host ends the game.
        game.assert_rejects(execution = "gossip")

        # Execute lleech instead (survives because host is alive)
        game.run(execution = "lleech", night = [
            game.point("lleech", "gossip"),
            game.point("poisoner", "lleech")
        ])
        game.assert_false(f"dead(lleech, {game.day()})")

        # Killing the lleech would end the game today since the lleech is droisoned.
        game.assert_rejects(execution = "lleech")
         
        # Execute host gossip instead
        game.run(execution = "gossip", night = [
            game.point("lleech", "fool"),
            game.point("poisoner", "fool"),
        ])
 
        # Now that the host is dead, killing the lleech is allowed.
        game.assert_rejects(execution = "lleech")

if __name__ == "__main__":
    import os
    try:
        unittest.main()
    except SystemExit as exc:
        os._exit(exc.code if isinstance(exc.code, int) else (0 if exc.code is None else 1))
    os._exit(0)
