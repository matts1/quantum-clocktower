import clingo
import itertools
import unittest
from game import QuantumGame

# Always assign tea_lady first so they're next to a minion and will thus never proc (unless we set order).
AUTO_ASSIGN = ["tea_lady", "fool", "mayor", "gossip"]

class TestGame(QuantumGame):
    def __init__(
        self,
        players: int = 7,
        demon: str = None,
        minions: list[str] = None,
        good: list[str] = None,
        # Auto assign roles. This is to reduce the state space.
        auto_assign: bool = True,
        order: list[str] = None,
        damsel: bool = None,
        bluffs = [],
        update_timelines: bool = False,
    ):
        minions = minions or []
        good = good or []
        constraints = []

        num_minions = 1 if players < 7 else (players - 1) // 3 - 1
        num_good = players - num_minions - 1
        if auto_assign:
            good = ([r for r in AUTO_ASSIGN if r not in good and r not in bluffs] + good)[-num_good:]

        self.demon = demon if demon is not None else "d"
        if demon is not None:
            constraints.append(f"starting_role({self.demon}, {demon}).")

        player_names = [self.demon]
        for role in good + minions:
            constraints.append(f"starting_role({role}, {role}).")
        
        minion_players = [name or f"m{i}" for name, i in itertools.zip_longest(minions, range(1, num_minions + 1))]
        player_names += minion_players

        for name, i in itertools.zip_longest(good, range(1, num_good + 1)):
            player_names.append(name or f"g{i}")

        if order is not None:
            assert set(order) <= set(player_names)
            player_names = order + [player for player in player_names if player not in order]

        super().__init__(
            players=player_names,
            demon=self.demon,
            minions=minion_players,
            bluffs=bluffs,
            damsel=damsel,
            update_timelines=update_timelines,
            initial_constraints=constraints,
        )

    def assert_accepts(self, night: list[str] = None, *, day: list[str] = None, execution: str = None, allow_game_end: bool = False):
        constraints = list(night or []) + list(day or [])
        if execution:
            constraints.append(self.executes(execution))
            
        night_ended = night is not None
        ctl = self._solve_fresh(constraints, night_ended=night_ended)
        if allow_game_end:
            ctl.assign_external(clingo.Function("allow_game_end", [clingo.Number(self._time)]), True)
        res = ctl.solve()
        if not res.satisfiable:
            print(f"\n❌ Expected constraints to be accepted, but they were REJECTED:")
            self.diagnose_unsat(constraints, night_ended=night_ended)
            raise AssertionError("Constraints rejected by solver.")

    def assert_rejects(self, night: list[str] = None, *, day: list[str] = None, execution: str = None, allow_game_end: bool = False):
        constraints = list(night or []) + list(day or [])
        if execution:
            constraints.append(self.executes(execution))
            
        night_ended = night is not None
        ctl = self._solve_fresh(constraints, night_ended=night_ended)
        if allow_game_end:
            ctl.assign_external(clingo.Function("allow_game_end", [clingo.Number(self._time)]), True)
        model_symbols = []
        def on_model(model):
            nonlocal model_symbols
            model_symbols = list(model.symbols(atoms=True))
            
        res = ctl.solve(on_model=on_model)
        if res.satisfiable:
            print(f"\n❌ Expected constraints to be rejected, but they were ACCEPTED!")
            print("Constraints:\n" + "\n".join(constraints))
            print("Satisfying model found:")
            for sym in sorted(model_symbols, key=str):
                if sym.name in ("role", "droisoned", "has_ability", "can_point", "can_recieve_number", "lycan_killed", "killed_at", "dead", "alive"):
                    print(f"  {sym}")
            raise AssertionError("Constraints accepted by solver, but expected rejection.")
