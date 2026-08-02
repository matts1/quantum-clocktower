import clingo

ctl = clingo.Control()
ctl.load("setup.lp")
ctl.load("helpers.lp")
ctl.load("roles.lp")
ctl.load("script.lp")

setup = [
    "player(pukka, 1).",
    "player(poisoner, 2).",
    "player(pixie, 3).",
    "player(gossip, 4).",
    "player(mayor, 5).",
    "player(tea_lady, 6).",
    "player(damsel, 7).",
    "player(fool, 8).",
    ":- not starting_demon(pukka).",
    ":- not starting_minion(poisoner).",
    "starting_role(pukka, pukka).",
    "starting_role(pixie, pixie).",
    "starting_role(gossip, gossip).",
    "starting_role(mayor, mayor).",
    "starting_role(tea_lady, tea_lady).",
    "starting_role(damsel, damsel).",
    "starting_role(fool, fool).",
    "starting_role(poisoner, poisoner).",
]

for f in setup:
    ctl.add("base", [], f)
ctl.ground([("base", [])])

night_1 = [
    "points(poisoner, 1, pixie).",
    "points(pukka, 1, tea_lady).",
    "recieves_role(pixie, 1, empath).",
]
ctl.add("step_1", [], "\n".join(night_1))
ctl.ground([("step_1", []), ("step", [clingo.Number(1)])])
ctl.assign_external(clingo.Function("night_ended", [clingo.Number(1)]), True)

ctl.add("step_2", [], """
points(poisoner, 2, tea_lady).
points(pukka, 2, tea_lady).
mad(pixie, empath, 2).
executed(mayor, 2).
recieves_number(pixie, 2, 1).
""")

ctl.ground([("step_2", []), ("step", [clingo.Number(2)])])
ctl.assign_external(clingo.Function("night_ended", [clingo.Number(2)]), True)

res = ctl.solve(on_model=lambda m: print("MODEL FOUND:", [str(s) for s in m.symbols(shown=True)]))
if not res.satisfiable:
    print("UNSATISFIABLE!")
