import clingo
import pathlib
import sys

_RULES = pathlib.Path(__file__).parent.glob("*.lp")

class QuantumGame:
    def __init__(
        self, 
        *,
        players: list[str], 
        demon: str,
        minions: list[str],
        bluffs: list[str],
        damsel: bool,
    ):
        """
        :param players: List of player names in seating order, e.g. ["alice", "bob", "charlie", ...]
        :param lp_files: List of file paths to ASP rule files (e.g. ["counts.lp", "roles.lp", "seating.lp"])
        :param demon: Name of a fixed Demon role (e.g. "pukka" or "imp")
        :param minions: List of Minion role names on the script/in play
        :param bluffs: List of 3 Demon bluff roles given by the Storyteller
        :param damsel: Whether the Damsel role is guaranteed in play
        """
        # Maintain player list order and map seat index = array index
        self.players = [p.lower() for p in players]
        self.timelines: dict[str, list[tuple[str, list[str]]]] = {p: [] for p in self.players}
        self._tick = 0
        # Odd = night, even = day
        self._time = 1
        
        # Initialize persistent Clingo controller ('0' = compute ALL valid models)
        self.ctl = clingo.Control(["0"])
        for rule in _RULES:
            try:
                self.ctl.load(str(rule))
            except BaseException as exc:
                raise RuntimeError(f"While loading {rule}") from exc

        
        # 1. Base Facts: Auto-assign seat numbers from list indices
        facts = [f"player({p}, {seat})." for seat, p in enumerate(self.players)]
        
        # Reject worlds where these facts are *not* true.
        # We use a double-inverse for things we know are true.
        facts.append(f":- not demon({demon}, 0).")
        for m in minions:
            facts.append(f":- not minion({m}, 0).")
        for b in bluffs:
            facts.append(f":- role(_, {b}, 0).")
        if damsel:
            facts.append(":- not role(_, damsel, 0).")
        else:
            facts.append(":- role(_, damsel, 0).")
        self.commit([])
        print("HELLO")
        self.commit(facts)
    
    def time(self) -> str:
        if self._time % 2 == 0:
            return f"Day {self._time // 2}, tick {self._tick}"
        else:
            return f"Night {(self._time + 1) // 2}, tick {self._tick}"

    def commit(self, constraints: list[str]):
        """
        Dynamically grounds new tick constraints into the active solver instance
        and updates every player's role timeline in real-time.
        """
        self._tick += 1
        fmt = self.time()
    
        self.ctl.add(fmt, [], "\n".join(constraints))
        self.ctl.ground([(fmt, [])])
        
        possibilities = {p: set() for p in self.players}
        
        def on_model(model):
            for symbol in model.symbols(shown=True):
                print(symbol)
                if symbol.name == "role" and len(symbol.arguments) == 3:
                    p, r, _ = symbol.arguments
                    p_str = str(p).lower()
                    if p_str in possibilities:
                        possibilities[p_str].add(str(r))

        result = self.ctl.solve(on_model=on_model)

        if not result.satisfiable:
            print(f"\n❌ CONTRADICTION reached at {fmt}! Game state is unsatisfiable, while trying to add:\n" + "\n".join(constraints))
            sys.exit(1)

        for player, roles in possibilities.items():
            sorted_roles = sorted(list(roles))
            self.timelines[player].append((fmt, sorted_roles))

    def print_player_timelines(self):
        """Prints the stored per-player timeline in seating order."""
        print("\n" + "=" * 70)
        print(" ROLE COLLAPSE TIMELINE BY PLAYER")
        print("=" * 70)

        for player in self.players:
            timeline = self.timelines[player]
            if not timeline:
                continue

            print(f"\n{player.capitalize()}:")

            for i, (label, roles) in enumerate(timeline):
                count = len(roles)
                role_str = ", ".join(roles)

                if count == 1:
                    print(f"  At {label}, collapsed to {roles[0].upper()}")
                elif i == 0:
                    print(f"  Initially   [{count:2d}] {role_str}")
                else:
                    print(f"  At {label}, [{count:2d}] {role_str}")