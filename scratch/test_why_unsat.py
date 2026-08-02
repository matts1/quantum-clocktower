import clingo

ctl = clingo.Control()
ctl.load("setup.lp")
ctl.load("helpers.lp")
ctl.load("roles.lp")
ctl.load("script.lp")

setup = [
    "player(lleech, 1).",
    "player(poisoner, 2).",
    "player(puzzlemaster, 3).",
    "player(clockmaker, 4).",
    "player(tea_lady, 5).",
    "player(mayor, 6).",
    "player(gossip, 7).",
    "player(fool, 8).",
    ":- not starting_demon(lleech).",
    ":- not starting_minion(poisoner).",
    "starting_role(lleech, lleech).",
    "starting_role(puzzlemaster, puzzlemaster).",
    "starting_role(clockmaker, clockmaker).",
    "starting_role(tea_lady, tea_lady).",
    "starting_role(mayor, mayor).",
    "starting_role(gossip, gossip).",
    "starting_role(fool, fool).",
    "starting_role(poisoner, poisoner).",
]

for f in setup:
    ctl.add("base", [], f)
ctl.ground([("base", [])])

# Night 1
night_1 = [
    "points(lleech, 1, tea_lady).",
    "points(poisoner, 1, tea_lady).",
    "recieves_number(clockmaker, 1, 2).",
]
ctl.add("step_1", [], "\n".join(night_1))
ctl.ground([("step_1", []), ("step", [clingo.Number(1)])])
ctl.assign_external(clingo.Function("night_ended", [clingo.Number(1)]), True)

# Turn 2 Night
night_2 = [
    "points(lleech, 2, lleech).",
    "points(poisoner, 2, puzzlemaster).",
]
ctl.add("step_2", [], "\n".join(night_2))
ctl.ground([("step_2", []), ("step", [clingo.Number(2)])])
ctl.assign_external(clingo.Function("night_ended", [clingo.Number(2)]), True)

# Turn 3 Day / Night 3
ctl.add("step_3", [], """
points(lleech, 3, lleech).
points(poisoner, 3, tea_lady).
puzzle_guess(puzzlemaster, mayor, lleech, 3).
""")

ctl.ground([("step_3", []), ("step", [clingo.Number(3)])])
ctl.assign_external(clingo.Function("night_ended", [clingo.Number(3)]), True)

res = ctl.solve(on_model=lambda m: print("MODEL FOUND:", [str(s) for s in m.symbols(shown=True) if "puzzle" in str(s) or "droisoned" in str(s)]))
if not res.satisfiable:
    print("UNSATISFIABLE!")
