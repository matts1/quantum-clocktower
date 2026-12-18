player(P) :- player(P, _).
num_players(N) :- N = #count { P : player(P) }.

script_role(R) :- townsfolk_character(R).
script_role(R) :- outsider_character(R).
script_role(R) :- minion_character(R).
script_role(R) :- demon_character(R).

in_play(R) :- starting_role(_, R).

base_outsiders(N - 5) :-
    num_players(N),
    N >= 5, N <= 6.

base_outsiders(O) :-
    num_players(N),
    N >= 7,
    O = (N - 1) \ 3.

outsider_count(O) :-
    base_outsiders(Base),
    in_play(baron),
    O = Base + 2.

outsider_count(O) :-
    base_outsiders(Base),
    not in_play(baron),
    O = Base.

minion_count(1) :-
    num_players(N),
    N >= 5, N <= 6.

minion_count(M) :-
    num_players(N),
    N >= 7,
    M = (N - 1) / 3 - 1.

% Every player must have a starting role
1 { starting_role(P, R) : script_role(R) } 1 :- player(P).
% No two players can share a starting role
:- player(P1), player(P2), P1 != P2, starting_role(P1, R), starting_role(P2, R).

starting_townsfolk(P) :- starting_role(P, R), townsfolk_character(R).
starting_outsider(P)  :- starting_role(P, R), outsider_character(R).
starting_minion(P)    :- starting_role(P, R), minion_character(R).
starting_demon(P)     :- starting_role(P, R), demon_character(R).

:- not 1 { starting_demon(P) : player(P) } 1.
:- minion_count(M), not M { starting_minion(P) : player(P) } M.
:- outsider_count(O), not O { starting_outsider(P) : player(P) } O.

% Evil players started as minion / demon
evil(P) :- starting_minion(P).
evil(P) :- starting_demon(P).

in_bag(R) :- starting_role(_, R).