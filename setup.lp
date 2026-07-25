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

minion_count(M) :-
    num_players(N),
    N >= 7,
    M = (N - 1) / 3 - 1.

% Every player must have a starting role
1 { role(P, R, 0) : script_role(R) } 1 :- player(P).
% No two players can share a starting role
:- player(P1), player(P2), P1 != P2, role(P1, R, 0), role(P2, R, 0).

townsfolk(P, T) :- role(P, R, T), townsfolk_character(R).
outsider(P, T) :- role(P, R, T), outsider_character(R).
minion(P, T) :- role(P, R, T), minion_character(R).
demon(P, T) :- role(P, R, T), demon_character(R).

% Evil players started as minion / demon
evil(P) :- minion(P, 0).
evil(P) :- demon(P, 0).

% Good players are any valid player who is not evil
% good(P) :- player(P, _), not evil(P).

in_bag(R) :- role(_, R, 0).