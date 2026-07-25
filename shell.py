import clingo
import pathlib
import sys

# Pass your lp files as command-line arguments: python shell.py counts.lp roles.lp seating.lp
_FILES = pathlib.Path(__file__).parent

print("=== Clocktower ASP Interactive Shell ===")
print("Type a constraint (e.g. :- not role(alice, poisoner, 0).) or 'exit'")

while True:
    try:
        query = input("\nQuery > ").strip()
        if query.lower() in ("exit", "quit"):
            break
        if not query:
            continue

        ctl = clingo.Control(["1"])
        for f in _FILES.glob("*.lp"):
            ctl.load(str(f))
        
        ctl.add("base", [], query)
        ctl.ground([("base", [])])
        
        res = ctl.solve(on_model=lambda m: print("\nSample World:\n ", " ".join([str(s) for s in m.symbols(shown=True) if s.name == "role"])))
        print(f"Result: {res}")

    except Exception as e:
        print(f"Syntax Error: {e}")