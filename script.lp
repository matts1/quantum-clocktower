% Townsfolk
townsfolk_character(clockmaker).
townsfolk_character(pixie).
townsfolk_character(empath).
townsfolk_character(mathematician).
townsfolk_character(gambler).
townsfolk_character(undertaker).
townsfolk_character(monk).
townsfolk_character(lycanthrope).
townsfolk_character(gossip).
townsfolk_character(fool).
townsfolk_character(tea_lady).
townsfolk_character(mayor).
townsfolk_character(cannibal).

% Outsiders
outsider_character(damsel).
outsider_character(drunk).
outsider_character(puzzlemaster).
outsider_character(barber).

% Minions
minion_character(poisoner).
minion_character(da).
minion_character(baron).
minion_character(mastermind).

% Demons
demon_character(pukka).
demon_character(vortox).
demon_character(lleech).

% We handle night orders a little differently from standard clocktower:
% * First night roles must have a position in the other night order as well, because it's possible (eg. cannibal, philosopher) to act on later nights.
% * If two roles adjacent in the night order cannot interact with one another, we combine them for performance reasons.

% First Night Order
first_night_order(1, lleech).
first_night_order(2, poisoner).
first_night_order(3, pukka).
first_night_order(4, da).
first_night_order(5, pixie).
first_night_order(5, empath).
first_night_order(5, clockmaker).
first_night_order(6, mathematician).

% Other Nights Order
other_night_order(1, poisoner).
other_night_order(2, monk).
other_night_order(2, da).
other_night_order(2, gambler).
other_night_order(3, lycanthrope).
other_night_order(4, pukka).
other_night_order(4, lleech).
other_night_order(4, vortox).
other_night_order(5, barber).
other_night_order(5, undertaker).
other_night_order(6, gossip).
other_night_order(7, empath).
other_night_order(7, clockmaker).
other_night_order(7, pixie).
other_night_order(8, mathematician).


