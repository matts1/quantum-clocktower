import clingo
import pathlib
import logging
import os
import sys
from typing import Optional

logger = logging.getLogger(__name__)

_RULES = list(pathlib.Path(__file__).parent.glob("*.lp"))

def _false(statement: str) -> str:
    statement = statement.strip()
    if not statement.endswith("."):
        statement += "."
    if statement.startswith(":- not "):
        return _false(statement[7:])
    if statement.startswith(":- "):
        return ":- not " + statement[3:]
    else:
        return ":- " + statement

def _true(statement: str) -> str:
    return _false(_false(statement))

class QuantumGame:
    def __init__(
        self, 
        *,
        players: list[str], 
        demon: str,
        minions: list[str],
        bluffs: list[str],
        damsel: bool,
        update_timelines: bool = True,
        initial_constraints: list[str] = None,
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
        self.timelines: dict[str, dict[str, tuple[list[str], str]]] = {}
        
        # Turn counter (1 turn = 1 day/night cycle, starting at Time=1 Night 1)
        self._time = 1
        self._history: list[str] = []
        self._grounded_steps: set[int] = set()
        self._incomplete_night = False
        self.update_timelines = update_timelines
        self.bluffs = [b.lower() for b in bluffs]
        self.ctl = self._fresh_control()

        facts = [
            f"player({p}, {seat + 1})." for seat, p in enumerate(self.players)
        ]
        
        # Reject worlds where these facts are *not* true.
        # We use a double-inverse because these are inferences based on the player's role,
        # not facts.
        facts.append(_true(f"starting_demon({demon})."))
        for m in minions:
            facts.append(_true(f"starting_minion({m})."))
        if damsel:
            facts.append(_true("starting_role(_, damsel)."))
        elif damsel == False:
            # damsel can be None, but only in tests.
            facts.append(_false("starting_role(_, damsel)."))
            
        if initial_constraints:
            facts.extend(initial_constraints)
        
        self._history.extend(facts)
        self.ctl.add("base", [], "\n".join(facts))
        self.ctl.ground([("base", [])])
        for b in self.bluffs:
            self.ctl.assign_external(clingo.Function("bluff", [clingo.Function(b)]), True)

        res = self.ctl.solve()
        if not res.satisfiable:
            print("\n❌ CONTRADICTION: The initial game setup is unsatisfiable!")
            print("Facts in history:")
            for fact in facts:
                print(f"  {fact}")
            sys.exit(1)
        
    def _fresh_control(self) -> clingo.Control:
        ctl = clingo.Control(["--warn=no-atom-undefined"])
        ctl.configuration.solve.enum_mode = "auto"
        for rule in _RULES:
            try:
                ctl.load(str(rule))
            except BaseException as exc:
                raise RuntimeError(f"While loading {rule}") from exc
        return ctl

    def _solve_fresh(self, constraints: list[str], night_ended: bool = False) -> clingo.Control:
        # Adding constraints requires mutation.
        # So we need to create a new solver.
        logger.debug(f"_solve_fresh time={self._time} night_ended={night_ended}")
        logger.debug(f"_history: {self._history}")
        logger.debug(f"constraints: {constraints}")
        ctl = self._fresh_control()
        ctl.add("base", [], "\n".join(self._history))
        ctl.ground([("base", [])])
        for b in self.bluffs:
            ctl.assign_external(clingo.Function("bluff", [clingo.Function(b)]), True)
        for t in range(1, self._time + 1):
            ctl.ground([("step", [clingo.Number(t)])])
            if t < self._time or night_ended:
                ctl.assign_external(clingo.Function("night_ended", [clingo.Number(t)]), True)
        ctl.add("check", [], "\n".join(constraints))
        ctl.ground([("check", [])])
        return ctl

    def solvable(self, constraints: list[str], night_ended: bool = False) -> bool:
        ctl = self._solve_fresh(constraints, night_ended=night_ended)
        res = ctl.solve()
        logger.debug(f"solvable({constraints}, night_ended={night_ended}) -> {res.satisfiable}")
        return res.satisfiable

    def diagnose_unsat(self, constraints: list[str], night_ended: bool = False):
        print("\n=== CONTRADICTION DIAGNOSIS ===")
        for c in constraints:
            if not self.solvable([c], night_ended=night_ended):
                print(f"  ❌ Incompatible standalone: {c.strip()}")
            else:
                print(f"  ✅ Compatible standalone: {c.strip()}")

    def now(self) -> int:
        return self._time

    def day(self) -> str:
        return f"{self._time}, 0"

    def time(self) -> str:
        # Returns a descriptive turn string
        return f"Day/Night {self._time}"

    def commit(self, constraints: list[str], update_timelines: Optional[bool] = None, night_ended: bool = True, allow_game_end: bool = False):
        """
        Dynamically grounds new tick constraints into the active solver instance
        and updates every player's role timeline in real-time.
        """
        constraints = list(constraints)
        label = f"Night {self._time}" if night_ended else f"Day {self._time}"
        block_name = f"commit_{len(self._history)}"
    
        self._history.extend(constraints)
        self.ctl.add(block_name, [], "\n".join(constraints))
        
        ground_list = [(block_name, [])]
        if self._time not in self._grounded_steps:
            ground_list.append(("step", [clingo.Number(self._time)]))
            self._grounded_steps.add(self._time)
            
        self.ctl.ground(ground_list)
        self.ctl.assign_external(clingo.Function("night_ended", [clingo.Number(self._time)]), night_ended)
        if allow_game_end:
            self.ctl.assign_external(clingo.Function("allow_game_end", [clingo.Number(self._time)]), True)
        
        if (update_timelines if update_timelines != None else self.update_timelines):
            possibilities = {p: set() for p in self.players}
            alive_players = set()
            dead_players = set()
            
            def on_model(model):
                for symbol in model.symbols(shown=True):
                    if symbol.name == "starting_role":
                        p, r = symbol.arguments
                        possibilities[str(p).lower()].add(str(r).title())
                    elif not night_ended and symbol.name == "alive_during_day":
                        p, t = symbol.arguments
                        if t.number == self._time:
                            alive_players.add(str(p).lower())
                    elif not night_ended and symbol.name == "dead_during_day":
                        p, t = symbol.arguments
                        if t.number == self._time:
                            dead_players.add(str(p).lower())
                    elif night_ended and symbol.name == "alive_after_night":
                        p, t = symbol.arguments
                        if t.number == self._time:
                            alive_players.add(str(p).lower())
                    elif night_ended and symbol.name == "dead_after_night":
                        p, t = symbol.arguments
                        if t.number == self._time:
                            dead_players.add(str(p).lower())
 
            self.ctl.configuration.solve.enum_mode = "brave"
            result = self.ctl.solve(on_model=on_model)
            self.ctl.configuration.solve.enum_mode = "auto"
 
            if not result.satisfiable:
                print(f"\n❌ CONTRADICTION reached at {label}! Game state is unsatisfiable, while trying to add:\n" + "\n".join(constraints))
                self.diagnose_unsat(constraints, night_ended=night_ended)
                sys.exit(1)
 
            phase_state = {}
            for player in self.players:
                is_alive = player in alive_players
                is_dead = player in dead_players
                if is_alive and not is_dead:
                    status = "alive"
                elif is_dead and not is_alive:
                    status = "dead"
                else:
                    status = "unknown"
 
                sorted_roles = sorted(list(possibilities[player]))
                phase_state[player] = (sorted_roles, status)
            
            self.timelines[label] = phase_state
        else:
            result = self.ctl.solve()
            if not result.satisfiable:
                print(f"\n❌ CONTRADICTION reached at {label}! Game state is unsatisfiable, while trying to add:\n" + "\n".join(constraints))
                self.diagnose_unsat(constraints, night_ended=night_ended)
                sys.exit(1)

    def print_timeline(self):
        """Prints the stored role collapse timeline grouped by phase."""
        print("\n" + "=" * 70)
        print(" ROLE COLLAPSE TIMELINE")
        print("=" * 70)
 
        prev_state = None
        for label, phase_state in self.timelines.items():
            printed_header = False
            for player in self.players:
                roles, status = phase_state[player]
                
                # Check for changes since the previous phase
                if prev_state is not None:
                    prev_roles, prev_status = prev_state[player]
                    roles_changed = roles != prev_roles
                    status_changed = status != prev_status
                else:
                    roles_changed = True
                    status_changed = True
                
                if not roles_changed and not status_changed:
                    continue
 
                if not printed_header:
                    print(f"\n{label}:")
                    printed_header = True
 
                if status == "dead":
                    emoji_str = "💀 "
                elif status == "unknown":
                    emoji_str = "❓ "
                else:
                    emoji_str = ""
 
                if roles_changed:
                    if len(roles) == 1:
                        role_str = roles[0]
                    else:
                        role_str = f"[{', '.join(roles)}]"
                else:
                    role_str = ""
 
                if status_changed and roles_changed:
                    print(f"  {player:12s}: {emoji_str}{role_str}")
                elif status_changed:
                    print(f"  {player:12s}: {emoji_str}")
                elif roles_changed:
                    print(f"  {player:12s}: {role_str}")
 
            prev_state = phase_state
            
    def print_player_timelines(self):
        self.print_timeline()

    def assert_true(self, statement: str, night_ended: bool = False):
        constraint = _false(statement)
        if self.solvable([constraint], night_ended=night_ended):
            ctl = self._solve_fresh([constraint], night_ended=night_ended)
            model_symbols = []
            ctl.solve(on_model=lambda m: model_symbols.extend(m.symbols(atoms=True)))
            print(f"\n❌ Assertion failed: '{statement}' is not guaranteed to be true. Found model where it is False:")
            for sym in sorted(model_symbols, key=str):
                if sym.name in ("role", "droisoned", "alive", "dead", "try_kill", "killed", "monk_protected"):
                    print(f"  {sym}")
            raise AssertionError(f"Assertion failed: '{statement}' is not guaranteed to be true.")

    def assert_false(self, statement: str, night_ended: bool = False):
        constraint = _true(statement)
        if self.solvable([constraint], night_ended=night_ended):
            ctl = self._solve_fresh([constraint], night_ended=night_ended)
            model_symbols = []
            ctl.solve(on_model=lambda m: model_symbols.extend(m.symbols(atoms=True)))
            print(f"\n❌ Assertion failed: '{statement}' is not guaranteed to be false. Found model where it is True:")
            for sym in sorted(model_symbols, key=str):
                if sym.name in ("role", "droisoned", "alive", "dead", "try_kill", "killed", "monk_protected"):
                    print(f"  {sym}")
            raise AssertionError(f"Assertion failed: '{statement}' is not guaranteed to be false.")

    def assert_maybe(self, statement: str):
        if not self.solvable([_false(statement)]):
            raise AssertionError(f"Assertion failed: '{statement}' is guaranteed to be true (not maybe).")
        if not self.solvable([_true(statement)]):
            raise AssertionError(f"Assertion failed: '{statement}' is guaranteed to be false (not maybe).")

    def point(self, player: str, target: str) -> str:
        self._valid_player(player)
        self._valid_player(target)
        return f"points({player.lower()}, {self.now()}, {target.lower()})."

    def recieve_number(self, player: str, number: int) -> str:
        self._valid_player(player)
        return f"recieves_number({player.lower()}, {self.now()}, {number})."

    def recieve_role(self, player: str, role: str) -> str:
        self._valid_player(player)
        return f"recieves_role({player.lower()}, {self.now()}, {role.lower()})."

    def mad(self, player: str, role: str) -> str:
        self._valid_player(player)
        return f"mad({player.lower()}, {role.lower()}, {self.now()})."

    def gossip(self, player: str, was_true: bool) -> str:
        self._valid_player(player)
        p = player.lower()
        facts = f"gossips({p}, {self.now()})."
        if was_true:
            facts += f"\ngossip_was_true({p}, {self.now()})."
        return facts

    def puzzle_guess(self, player: str, guess: str, learns: str) -> str:
        self._valid_player(player)
        return f"puzzle_guess({player.lower()}, {guess.lower()}, {learns.lower()}, {self.now()})."
    
    def damsel_guess(self, guesser: str, target: str) -> str:
        self._valid_player(guesser)
        self._valid_player(target)
        return f"damsel_guess({guesser.lower()}, {target.lower()}, {self.now()})."
    
    def gamble(self, player: str, target: str, role: str) -> str:
        self._valid_player(player)
        self._valid_player(target)
        return f"gambles({player.lower()}, {self.now()}, {target.lower()}, {role.lower()})."

    def barber_swap(self, demon: str, first: str, second: str) -> str:
        self._valid_player(demon)
        self._valid_player(first)
        self._valid_player(second)
        return f"barber_swap({demon.lower()}, {first.lower()}, {second.lower()}, {self.now()})."
    
    def executes(self, player: str) -> str:
        self._valid_player(player)
        return f"executed({player.lower()}, {self.now()})."

    def is_dead(self, player: str) -> str:
        self._valid_player(player)
        return _false(f"alive({player.lower()}, {self.now()}).")

    def is_alive(self, player: str) -> str:
        self._valid_player(player)
        return _false(f"dead({player.lower()}, {self.now()}).")

    def _valid_player(self, player):
        assert player.lower() in self.players, f"Invalid player name {player}"
    
    def evil_wins(self):
        return _true(f"evil_victory({self.now()}).")

    def good_wins(self):
        return _true(f"good_victory({self.now()}).")
    
    def run(self, *, day: list[str] = None, execution: str = None, night: Optional[list[str]] = None, allow_game_end: bool = False):
        if self._incomplete_night:
            raise RuntimeError(f"Cannot run day phase of Turn {self._time} twice without completing the night.")
        self._incomplete_night = night is None
        all_constraints = list(night or []) + list(day or [])
        if execution:
            all_constraints.append(self.executes(execution))
        self.commit(all_constraints, night_ended=not self._incomplete_night, allow_game_end=allow_game_end)
        if not self._incomplete_night:
            self._time += 1

    def assert_role(self, player: str, role: str):
        self.assert_roles(player, [role])

    def assert_roles(self, player: str, roles: list[str]):
        assert self.update_timelines, "assert_roles requires update_timelines=True"
        last_phase = list(self.timelines.keys())[-1]
        last_state = self.timelines[last_phase]
        possibilities = {r.lower() for r in last_state[player.lower()][0]}
        expected = {r.lower() for r in roles}
        if possibilities != expected:
            self.print_timeline()
            raise AssertionError(f"Expected possibilities for {player} to be {roles}, but got {last_state[player.lower()][0]}")