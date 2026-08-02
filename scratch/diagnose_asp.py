import clingo

with open("roles.lp", "r") as f:
    lines = f.readlines()

new_lines = []
for i, line in enumerate(lines):
    stripped = line.strip()
    if i+1 in (72, 73, 74, 75):
        # We will replace these lines in the actual execution block
        pass
    elif i+1 in (77, 78, 79, 80):
        pass
    else:
        new_lines.append(line)

# Let's insert the new constraints
new_constraints = """
:- has_ability(P, R, t, Order), night_order(t, Order, R),
   not droisoned(P, t, Order),
   not is_vortox_at(P, t, Order),
   recieves_number(P, t, NGot), correct_number(P, R, t, Order, NWant), NGot != NWant.

:- has_ability(P, R, t, Order), night_order(t, Order, R),
   not droisoned(P, t, Order),
   not is_vortox_at(P, t, Order),
   recieves_role(P, t, RGot), correct_role(P, R, t, Order, RWant), RGot != RWant.
"""

# Let's insert them right before line 82
roles_modified = "".join(new_lines[:71]) + new_constraints + "".join(new_lines[71:])

with open("scratch/debug_roles.lp", "w") as f:
    f.write(roles_modified)

# Run clingo with debug_roles.lp
ctl = clingo.Control()
ctl.load("setup.lp")
ctl.load("helpers.lp")
ctl.load("scratch/debug_roles.lp")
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

% Force link to tea_lady:
:- not pixie_link(pixie, tea_lady, empath, 1).
""")

ctl.ground([("step_2", []), ("step", [clingo.Number(2)])])
ctl.assign_external(clingo.Function("night_ended", [clingo.Number(2)]), True)

res = ctl.solve()
if not res.satisfiable:
    print("UNSATISFIABLE with user proposed constraints!")
else:
    print("SATISFIABLE with user proposed constraints!")
