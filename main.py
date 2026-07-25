from game import QuantumGame

game = QuantumGame(
    players = [f"p{i + 1}" for i in range(12)],
    demon = "p1",
    minions = ["p2", "p3"],
    bluffs = ["tea_lady", "pixie", "undertaker"],
    damsel = False,
)

game.print_player_timelines()