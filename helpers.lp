% Seating and Distances in a Circle (Independent of tick)
clockwise_dist(S1, S2, D) :-
    player(_, S1), player(_, S2), S1 != S2,
    num_players(N),
    D = (S2 - S1 + N) \ N.

seating_dist(S1, S2, D) :- clockwise_dist(S1, S2, D), clockwise_dist(S2, S1, C2), D <= C2.
seating_dist(S1, S2, D) :- clockwise_dist(S2, S1, D), clockwise_dist(S1, S2, C1), D < C1.
right_neighbour(S1, S2) :- clockwise_dist(S1, S2, 1).
left_neighbour(S1, S2) :- clockwise_dist(S2, S1, 1).

% Static evil seat mapping
evil_seat(S) :- player(P, S), evil(P).

% Find maximum order index in script.lp
ticks_per_night(M) :- M = #max { Order : first_night_order(Order, _) ; Order : other_night_order(Order, _) }.
% Day is order 0 of each night
ticks_per_24_hours(M + 1) :- ticks_per_night(M).

% End of night 1
end_of_night(1, M) :- M = #max { Order : first_night_order(Order, _) }.

#external bluff(R) : script_role(R).
:- starting_role(P, R), bluff(R).

#program step(t).

time(t).

% End of night tonight (Time t > 1)
end_of_night(t, M) :- M = #max { Order : other_night_order(Order, _) }, time(t), t > 1.

% Dynamic Night Order Mapping for turn Time (t)
night_order(t, Order, Role) :- first_night_order(Order, Role), t = 1.
night_order(t, Order, Role) :- other_night_order(Order, Role), t > 1.

% Active order tonight (t)
tick(t, Order) :- night_order(t, Order, _).
tick(t, 0)     :- day(t, 0).

% Time phase helpers (macro-time turn)
day(t, 0)         :- time(t), t > 1. % There is no Day 1
night(t, Order)   :- night_order(t, Order, _).

% 1. Stage-to-stage tonight
prev_tick(t, Order, t, Order - 1) :-
    night(t, Order), Order > 1.

% 2. Night Stage 1 tonight connects to Day today (t, 0)
prev_tick(t, 1, t, 0) :-
    night(t, 1).

% 3. Day today (t, 0) connecting to yesterday's Night end (t-1, M)
prev_tick(t, 0, t - 1, M) :-
    day(t, 0),
    end_of_night(t - 1, M).

% spent_ability propagation
spent_ability(P, Ability, t, Order) :-
    spent_ability(P, Ability, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder).

had_role_on_previous_night(P, R, t, Order) :-
    role(P, R, T_prev, M),
    end_of_night(T_prev, M),
    T_prev < t,
    time(t), Order = 0..8.

first_night_as_role(P, R, t, Order) :-
    night(t, Order),
    role(P, R, t, Order),
    not had_role_on_previous_night(P, R, t, Order).

first_night_having_ability(P, R, t, Order) :-
    has_ability(P, R, t, Order),
    not had_ability_on_previous_night(P, R, t, Order).

had_ability_on_previous_night(P, R, t, Order) :-
    has_ability(P, R, T_prev, M),
    end_of_night(T_prev, M),
    T_prev < t,
    time(t), Order = 0..8.

townsfolk(P, t, Order) :- role(P, R, t, Order), townsfolk_character(R).
outsider(P, t, Order) :- role(P, R, t, Order), outsider_character(R).
minion(P, t, Order) :- role(P, R, t, Order), minion_character(R).
demon(P, t, Order) :- role(P, R, t, Order), demon_character(R).

% External execution declaration at turn t mapped to Day (t, 0)
#external executed(P, t) : player(P, S).
executed(P, t, 0) :- executed(P, t).

try_kill(P, t, 0) :- executed(P, t, 0).
try_kill(P, t, Order) :- demon_kill_at(P, t, Order).

fool_survives(P, t, Order) :-
    try_kill(P, t, Order),
    not immortal(P, t, Order),
    has_ability(P, fool, t, Order),
    prev_tick(t, Order, PrevTime, PrevOrder),
    alive(P, PrevTime, PrevOrder),
    not droisoned(P, t, Order),
    not spent_ability(P, fool, t, Order).

spent_ability(P, fool, t, Order) :-
    fool_survives(P, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder).

% try_kill results in death if alive, not immortal, and did not survive via Fool ability
killed_at(P, t, Order) :-
    try_kill(P, t, Order),
    prev_tick(t, Order, PrevTime, PrevOrder),
    alive(P, PrevTime, PrevOrder),
    not immortal(P, t, Order),
    not fool_survives(P, t, Order).

% Life state propagation
dead(P, t, Order) :-
    dead(P, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder).

dead(P, t, Order) :-
    killed_at(P, t, Order).

alive(P, t, Order) :-
    player(P, _),
    not dead(P, t, Order),
    time(t), Order = 0..8.




% Seat-based life status
dead(S, t, Order) :- player(P, S), dead(P, t, Order).
alive(S, t, Order) :- player(P, S), alive(P, t, Order).

% Neighbors at Time, Order
right_living_neighbour(S1, S2, t, Order) :-
    right_neighbour(S1, S2),
    alive(S2, t, Order).

right_living_neighbour(S1, S3, t, Order) :-
    right_neighbour(S1, S2),
    dead(S2, t, Order),
    right_living_neighbour(S2, S3, t, Order).

left_living_neighbour(S1, S2, t, Order) :-
    left_neighbour(S1, S2),
    alive(S2, t, Order).

left_living_neighbour(S1, S3, t, Order) :-
    left_neighbour(S1, S2),
    dead(S2, t, Order),
    left_living_neighbour(S2, S3, t, Order).

evil_neighbours(S, t, Order, 2) :-
    right_living_neighbour(S, R, t, Order),
    left_living_neighbour(S, L, t, Order),
    evil_seat(R), evil_seat(L).

evil_neighbours(S, t, Order, 1) :-
    right_living_neighbour(S, R, t, Order),
    left_living_neighbour(S, L, t, Order),
    evil_seat(R), not evil_seat(L).

evil_neighbours(S, t, Order, 1) :-
    right_living_neighbour(S, R, t, Order),
    left_living_neighbour(S, L, t, Order),
    not evil_seat(R), evil_seat(L).

evil_neighbours(S, t, Order, 0) :-
    right_living_neighbour(S, R, t, Order),
    left_living_neighbour(S, L, t, Order),
    not evil_seat(R), not evil_seat(L).

% Clockmaker number calculation
clockmaker_candidate(D, t, Order) :-
    demon(P_demon, t, Order), player(P_demon, S_demon),
    minion(P_minion, t, Order), player(P_minion, S_minion),
    seating_dist(S_demon, S_minion, D).

clockmaker_number(t, Order, D) :-
    D = #min { Dist : clockmaker_candidate(Dist, t, Order) },
    clockmaker_candidate(D, t, Order).

% Turn-level helpers (value at the end of turn t, i.e. end of night M)
dead(P, t) :- dead(P, t, M), end_of_night(t, M).
alive(P, t) :- alive(P, t, M), end_of_night(t, M).
droisoned(P, t) :- droisoned(P, t, M), end_of_night(t, M).
role(P, R, t) :- role(P, R, t, M), end_of_night(t, M).

% Clockmaker turn-level helper (value tonight at clockmaker's wake stage)
clockmaker_number(t, D) :- clockmaker_number(t, Order, D), night_order(t, Order, clockmaker).

% Empath turn-level helper (value tonight at empath's wake stage)
evil_neighbours(S, t, N) :- evil_neighbours(S, t, Order, N), night_order(t, Order, empath).

% Drunk acts as droisoned source
droisoned(P, t, Order) :- role(P, drunk, t, Order).

% Game ends if no demon is alive, or if only 2 players remain alive.
any_demon_alive(t, Order) :-
    demon(P, t, Order),
    player(P, S),
    alive(S, t, Order).

tick_exists(t, Order) :- day(t, Order).
tick_exists(t, Order) :- night(t, Order).

demon_died_by_execution(t) :-
    role(P, R, t, 0),
    demon_character(R),
    killed_at(P, t, 0),
    prev_tick(t, 0, PrevTime, PrevOrder),
    alive(P, PrevTime, PrevOrder).

mastermind_candidate(t, Order) :-
    demon_died_by_execution(t),
    tick(t, Order).
mastermind_candidate(t, 0) :-
    demon_died_by_execution(t - 1),
    tick(t, 0).

mastermind_active(t, Order) :-
    mastermind_candidate(t, Order),
    has_ability(P, mastermind, t, Order),
    not droisoned(P, t, Order).

good_victory(t, Order) :-
    tick_exists(t, Order),
    not any_demon_alive(t, Order),
    not mastermind_active(t, Order).
good_victory(t, Order) :-
    good_victory(PrevT, PrevOrder),
    prev_tick(t, Order, PrevT, PrevOrder).

living_players(t, Order, N) :-
    tick_exists(t, Order),
    N = #count { Player : player(Player, _), alive(Player, t, Order) }.

player_wins(P, t, 0) :-
    tick_exists(t, 0),
    prev_tick(t, 0, PrevTime, PrevOrder),
    living_players(PrevTime, PrevOrder, 3),
    not executed(_, t, 0),
    has_ability(P, mayor, t, 0),
    not droisoned(P, t, 0).

evil_win_condition(t, Order) :-
    living_players(t, Order, N),
    N <= 2.

player_loses(P, t, 0) :-
    mastermind_active(t - 1, 0),
    mastermind_active(t, 0),
    executed(P, t, 0).

% A player winning triggers victory for their team:
good_victory(t, Order) :-
    player_wins(P, t, Order),
    not evil(P).

evil_win_condition(t, Order) :-
    player_wins(P, t, Order),
    evil(P).

% A player losing triggers victory for the opposing team:
good_victory(t, Order) :-
    player_loses(P, t, Order),
    evil(P).

evil_win_condition(t, Order) :-
    player_loses(P, t, Order),
    not evil(P).

% Good win ties within a game state
evil_victory(t, Order) :-
   evil_win_condition(t, Order),
   not good_victory(t, Order).

game_ended(t, Order) :- good_victory(t, Order).
game_ended(t, Order) :- evil_victory(t, Order).

:- game_ended(t, Order), tick_exists(t, Order), not allow_game_end(t).


% Interface predicates for timeline query
dead_during_day(P, t) :- dead(P, t, 0).
alive_during_day(P, t) :- alive(P, t, 0).
dead_after_night(P, t) :- dead(P, t, M), end_of_night(t, M).
alive_after_night(P, t) :- alive(P, t, M), end_of_night(t, M).

#external allow_game_end(t).

good_victory(t) :- good_victory(t, _).
evil_victory(t) :- evil_victory(t, _).

#show good_victory/1.
#show evil_victory/1.
#show starting_role/2.
#show dead_during_day/2.
#show alive_during_day/2.
#show dead_after_night/2.
#show alive_after_night/2.
