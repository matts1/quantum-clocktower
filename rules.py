MAX_TICKS = 100

def dead_stays_dead(players):
    return [
        Implies(Not(IsAlive(p, t)), Not(IsAlive(p, t + 1)))
        for p in players
        for t in range(MAX_TICKS - 1)
    ]

def rule_inertia(players, max_ticks):
    return [
        Implies(And(Role(p, t), ))
        for p in players
        for t in range(MAX_TICKS - 1)
    ]