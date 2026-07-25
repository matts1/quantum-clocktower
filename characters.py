from enum import Enum, auto
from z3 import EnumSort, Const

# =====================================================================
# 1. PYTHON ENUMS (Segmented by Team)
# =====================================================================

class Character(Enum):
    CLOCKMAKER = "Clockmaker"
    PIXIE = "Pixie"
    EMPATH = "Empath"
    MATHEMATICIAN = "Mathematician"
    GAMBLER = "Gambler"
    UNDERTAKER = "Undertaker"
    MONK = "Monk"
    LYCANTHROPE = "Lycanthrope"
    GOSSIP = "Gossip"
    FOOL = "Fool"
    TEA_LADY = "Tea Lady"
    MAYOR = "Mayor"
    CANNIBAL = "Cannibal"

    DAMSEL = "Damsel"
    DRUNK = "Drunk"
    PUZZLEMASTER = "Puzzlemaster"
    BARBER = "Barber"

    POISONER = "Poisoner"
    DA = "Devil's Advocate"
    BARON = "Baron"
    MASTERMIND = "Mastermind"

    PUKKA = "Pukka"
    VORTOX = "Vortox"
    LLEECH = "Lleech"




# =====================================================================
# 3. NIGHT ORDER LISTS (For Night Phase Iteration)
# =====================================================================

FIRST_NIGHT_ORDER = [
    Outsider.DAMSEL.value,
    Demon.LLEECH.value,
    Minion.POISONER.value,
    Minion.DEVILS_ADVOCATE.value,
    Demon.PUKKA.value,
    Townsfolk.PIXIE.value,
    Townsfolk.EMPATH.value,
    Townsfolk.CLOCKMAKER.value,
    Townsfolk.MATHEMATICIAN.value,
]

OTHER_NIGHTS_ORDER = [
    Minion.POISONER.value,
    Townsfolk.MONK.value,
    Minion.DEVILS_ADVOCATE.value,
    Townsfolk.GAMBLER.value,
    Townsfolk.LYCANTHROPE.value,
    Demon.PUKKA.value,
    Demon.LLEECH.value,
    Demon.VORTOX.value,
    Outsider.BARBER.value,
    Townsfolk.GOSSIP.value,
    Townsfolk.EMPATH.value,
    Townsfolk.UNDERTAKER.value,
    Townsfolk.MATHEMATICIAN.value,
]


# =====================================================================
# 4. Z3 ENUMSORT SETUP FACTORY
# =====================================================================

def create_z3_role_sort():
    """
    Creates and returns the Z3 EnumSort and a helper dictionary
    mapping Python role string names to Z3 AST constants.
    """
    Z3RoleSort, z3_role_constants = EnumSort('Z3Role', ALL_ROLE_STRINGS)

    # Map "Clockmaker" -> Z3Role.Clockmaker constant
    role_to_z3 = dict(zip(ALL_ROLE_STRINGS, z3_role_constants))

    # Map Z3Role.Clockmaker -> "Clockmaker" string for output reading
    z3_to_role = {str(z3_val): name for name, z3_val in role_to_z3.items()}

    return Z3RoleSort, role_to_z3, z3_to_role