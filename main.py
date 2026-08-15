from game import QuantumGame
import os

game = QuantumGame(
    players = [f"p{i + 1}" for i in range(12)],
    demon = "p1",
    minions = ["p2", "p3"],
    bluffs = ["tea_lady", "pixie", "undertaker"],
    damsel = True,
)

game.run(night = [
    game.point("p1", "p3"),
    game.recieve_number("p5", 1)
])

game.print_timeline()

# Garbage collection is really slow, this bypasses it.
os._exit(0)