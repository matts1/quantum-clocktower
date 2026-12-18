#program base.

% Decoupling Role and Active Ability
even_if_dead_ability(puzzlemaster).

% If the drunk exists, it must be a token not in the bag and not a demon bluff.
1 { drunk_token(R) : townsfolk_character(R) } 1 :-
    starting_role(_, drunk).
:- drunk_token(R), starting_role(_, R).
:- drunk_token(R), bluff(R).

% ==========================================
% INCREMENTAL STEP PROGRAM (Per Turn t)
% ==========================================
#program step(t).

% Dynamic actions declared as external (committed at turn t)
#external recieves_number(P, t, N) : player(P, S), alive(S, t, 1), N = 0..12.
#external points(P, t, At) : player(P, S), alive(S, t, 1), player(At, S_at).
#external gossips(P, t) : player(P, S).
#external mad(P, R, t) : player(P, S), script_role(R).
#external gossip_was_true(P, t) : player(P, S).
#external puzzle_guess(P, PDrunk, PLearns, t) : player(P, S), alive(S, t, 1), player(PDrunk, S_drunk), player(PLearns, S_learns).
#external recieves_role(P, t, Role) : player(P, S), alive(S, t, 1), script_role(Role).
#external gambles(P, t, At, Role) : player(P, S), alive(S, t, 1), player(At, S_at), script_role(Role).

can_keep_ability(P, R, t, Order) :-
    player(P, _),
    script_role(R),
    prev_tick(t, Order, PrevTime, PrevOrder),
    1 { alive(P, PrevTime, PrevOrder) ; even_if_dead_ability(R) },
    not spent_ability_in_prev_tick(P, R, t, Order).

% Players have abilities if they did not spend it in the previous tick
has_ability(P, R, t, Order) :-
    role(P, R, t, Order),
    can_keep_ability(P, R, t, Order).

spent_ability_in_prev_tick(P, R, t, Order) :-
    spent_ability(P, R, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder).

% Waking players must perform their action / receive info
#external night_ended(t).

:- has_ability(P, R, t, Order), night_order(t, Order, R),
   can_point(P, _, t), not points(P, t, _), night_ended(t).

:- has_ability(P, R, t, Order), night_order(t, Order, R),
   can_recieve_number(P, t), not recieves_number(P, t, _), night_ended(t).

:- has_ability(P, R, t, Order), night_order(t, Order, R),
   can_recieve_role(P, t), not recieves_role(P, t, _), night_ended(t).

:- has_ability(P, R, t, Order), night_order(t, Order, R),
   can_gamble(P, t), not gambles(P, t, _, _), night_ended(t).

% Permission constraints
:- recieves_role(P, t, Role), script_role(Role), not can_recieve_role(P, t).
:- recieves_number(P, t, N), N = 0..12, not can_recieve_number(P, t).
:- gambles(P, t, At, R), player(At, _), script_role(R), not can_gamble(P, t).
:- points(P, t, At), player(At, _), not can_point(P, At, t).

% General Vortox Constraints at Order
is_vortox_at(P, t, Order) :-
    has_ability(V, vortox, t, Order),
    not droisoned(V, t, Order),
    townsfolk(P, t, Order),
    not monk_protected(P, t, Order).

% Rule out all worlds where Townsfolk recieve true info in a vortox game at their waking stage
:- is_vortox_at(P, t, Order),
   has_ability(P, R, t, Order), night_order(t, Order, R),
   recieves_number(P, t, N), correct_number(P, R, t, Order, N).

:- is_vortox_at(P, t, Order),
   has_ability(P, R, t, Order), night_order(t, Order, R),
   recieves_role(P, t, Role), correct_role(P, R, t, Order, Role).

% Rule out all worlds where players recieve false info when not droisoned and not vortoxed
:- has_ability(P, R, t, Order), night_order(t, Order, R),
   not droisoned(P, t, Order),
   not is_vortox_at(P, t, Order),
   recieves_number(P, t, NGot), correct_number(P, R, t, Order, NWant), NGot != NWant.

:- has_ability(P, R, t, Order), night_order(t, Order, R),
   not droisoned(P, t, Order),
   not is_vortox_at(P, t, Order),
   recieves_role(P, t, RGot), correct_role(P, R, t, Order, RWant), RGot != RWant.

% ==========================================
% CHARACTER RULES
% ==========================================

% --- 1. Clockmaker (Townsfolk) ---
can_recieve_number(P, t) :-
    has_ability(P, clockmaker, t, Order),
    night_order(t, Order, clockmaker),
    first_night_having_ability(P, clockmaker, t, Order).

correct_number(P, clockmaker, t, Order, N) :-
    player(P, _),
    has_ability(P, clockmaker, t, Order),
    clockmaker_number(t, Order, N).


% --- 2. Pixie (Townsfolk) ---
% Pixie is attached to a player and a role. These are independent.
1 { pixie_link(P, P_link, R_saw, t) :
        player(P_link), P != P_link,
        role(P_link, R_link, t, Order),
        recieves_role(P, t, R_saw),
        % Both the role they see and the player they're attached to are independent. 
        townsfolk_character(R_link),
        townsfolk_character(R_saw)
  } 1 :-
    first_night_having_ability(P, pixie, t, Order).
pixie_link(P, P_link, R_saw, t) :-
    pixie_link(P, P_link, R_saw, PrevTime),
    has_ability(P, pixie, t, _),
    time(t), PrevTime = t - 1.

can_recieve_role(P, t) :-
    has_ability(P, pixie, t, Order),
    night_order(t, Order, pixie),
    first_night_having_ability(P, pixie, t, Order).

% Pixie cannot recieve a non-townsfolk, even if droisoned
:- has_ability(P, pixie, t, Order), night_order(t, Order, pixie), recieves_role(P, t, R), not townsfolk_character(R).

% In a vortox game rather than recieving any player other than one they're linked to, they must specifically recieve an out of play character.
:- has_ability(P, pixie, t, Order), night_order(t, Order, pixie), is_vortox_at(P, t, Order), recieves_role(P, t, R), role(_, R, t, Order).

correct_role(P, pixie, t, Order, R) :-
    has_ability(P, pixie, t, Order),
    pixie_link(P, P_link, _, t),
    role(P_link, R, t, Order).

has_pixie_ability(P, R_saw, t, Order_die) :-
    has_ability(P, pixie, t, Order_die),
    not droisoned(P, t, Order_die),
    pixie_link(P, P_link, R_saw, t),
    killed_at(P_link, t, Order_die),
    mad(P, R_saw, t).

% They have the ability they gained as long as they have the pixie ability
has_pixie_ability(P, R_saw, t, Order) :-
    has_ability(P, pixie, t, Order),
    has_pixie_ability(P, R_saw, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder).

% Similar logic to standard has_ability propogation logic.
has_ability(P, R_saw, t, Order) :-
    has_pixie_ability(P, R_saw, t, Order),
    can_keep_ability(P, R_saw, t, Order).

% --- 3. Empath (Townsfolk) ---
can_recieve_number(P, t) :-
    has_ability(P, empath, t, Order),
    night_order(t, Order, empath).

correct_number(P, empath, t, Order, N) :-
    player(P, S),
    has_ability(P, empath, t, Order),
    evil_neighbours(S, t, Order, N).


% --- 4. Mathematician (Townsfolk) ---
can_recieve_number(P, t) :-
    has_ability(P, mathematician, t, Order),
    night_order(t, Order, mathematician).

% Droisoning caused by another character's ability (including the official Drunk jinx),
% excluding Cannibal's self-poisoning from eating an evil player.
droisoned(P, t, Order) :- externally_droisoned(P, t, Order).

info_affected_at(Q, t, Order) :- externally_droisoned(Q, t, Order).
info_affected_at(Q, t, Order) :- is_vortox_at(Q, t, Order).

in_play_other(Q, R, t, Order) :-
    role(P2, R, t, Order),
    player(Q),
    P2 != Q.

% Number-receiving abilities (Clockmaker, Empath) returning wrong info.
abnormal_ability(Q, t) :-
    has_ability(Q, R, t, Order),
    R != mathematician,
    night_order(t, Order, R),
    recieves_number(Q, t, N),
    correct_number(Q, R, t, Order, NWant),
    N != NWant,
    info_affected_at(Q, t, Order).

% Undertaker returning wrong role.
abnormal_ability(Q, t) :-
    has_ability(Q, undertaker, t, Order),
    night_order(t, Order, undertaker),
    recieves_role(Q, t, RGot),
    correct_role(Q, undertaker, t, Order, RWant),
    RGot != RWant,
    info_affected_at(Q, t, Order).

% Pixie shown an out-of-play role (or self), or failing to gain ability while mad due to droisoning.
abnormal_ability(Q, t) :-
    has_ability(Q, pixie, t, Order),
    night_order(t, Order, pixie),
    first_night_having_ability(Q, pixie, t, Order),
    recieves_role(Q, t, RGot),
    not in_play_other(Q, RGot, t, Order),
    info_affected_at(Q, t, Order).

abnormal_ability(Q, t) :-
    has_ability(Q, pixie, t, Order),
    externally_droisoned(Q, t, Order),
    pixie_link(Q, P_link, R_saw, t),
    killed_at(P_link, t, Order),
    mad(Q, R_saw, t).

% Gambler guessing wrong and failing to trigger death due to droisoning.
abnormal_ability(Q, t) :-
    has_ability(Q, gambler, t, Order),
    night_order(t, Order, gambler),
    gambles(Q, t, At, R),
    not role(At, R, t, Order),
    externally_droisoned(Q, t, Order).

% Monk failing to protect target from a Demon effect due to droisoning.
monk_unprotected_hit(At, t, Order) :-
    demon_kill_at(At, t, Order),
    not monk_protected(At, t, Order),
    prev_tick(t, Order, PT, PO),
    alive(At, PT, PO).

monk_unprotected_hit(At, t, Order) :-
    points(Pk, t, At),
    has_ability(Pk, pukka, t, Order),
    night_order(t, Order, pukka),
    not droisoned(Pk, t, Order),
    not monk_protected(At, t, Order).

monk_unprotected_hit(At, t, Order) :-
    is_vortox_at(At, t, Order),
    has_ability(At, R, t, Order),
    R != mathematician,
    night_order(t, Order, R),
    recieves_number(At, t, N),
    correct_number(At, R, t, Order, NWant),
    N != NWant.

monk_unprotected_hit(At, t, Order) :-
    is_vortox_at(At, t, Order),
    has_ability(At, undertaker, t, Order),
    night_order(t, Order, undertaker),
    recieves_role(At, t, RGot),
    correct_role(At, undertaker, t, Order, RWant),
    RGot != RWant.

monk_unprotected_hit(At, t, Order) :-
    is_vortox_at(At, t, Order),
    has_ability(At, pixie, t, Order),
    night_order(t, Order, pixie),
    first_night_having_ability(At, pixie, t, Order),
    recieves_role(At, t, RGot),
    not in_play_other(At, RGot, t, Order).

abnormal_ability(Q, t) :-
    points(Q, t, At),
    night_order(t, I_monk, monk),
    Order > I_monk,
    has_ability(Q, monk, t, Order),
    externally_droisoned(Q, t, Order),
    monk_unprotected_hit(At, t, Order).

% Lycanthrope failing to attempt a kill on a living good player due to droisoning.
abnormal_ability(Q, t) :-
    lycan_killed(Q, _, t, Order),
    externally_droisoned(Q, t, Order).

% Gossip failing to attempt a kill after a true statement due to droisoning.
abnormal_ability(Q, t) :-
    has_ability(Q, gossip, t, Order),
    night_order(t, Order, gossip),
    gossips(Q, t),
    gossip_was_true(Q, t),
    externally_droisoned(Q, t, Order).

% Fool dying on first death attempt due to droisoning.
abnormal_ability(Q, t) :-
    try_kill(Q, t, Order),
    has_ability(Q, fool, t, Order),
    not spent_ability(Q, fool, t, Order),
    not immortal(Q, t, Order),
    prev_tick(t, Order, PT, PO),
    alive(Q, PT, PO),
    externally_droisoned(Q, t, Order).

% Tea Lady failing to save a good neighbour when both alive neighbours are good due to droisoning.
abnormal_ability(Q, t) :-
    has_ability(Q, tea_lady, t, Order),
    externally_droisoned(Q, t, Order),
    prev_tick(t, Order, PT, PO),
    player(Q, S),
    left_living_neighbour(S, L_seat, PT, PO), player(L, L_seat), not evil(L),
    right_living_neighbour(S, R_seat, PT, PO), player(R, R_seat), not evil(R),
    P_neighbor = (L; R),
    killed_at(P_neighbor, t, Order).

% Mayor failing to win in final 3 with no execution due to droisoning.
abnormal_ability(Q, t) :-
    day(t, 0),
    prev_tick(t, 0, PT, PO),
    living_players(PT, PO, 3),
    not executed(_, t, 0),
    has_ability(Q, mayor, t, 0),
    externally_droisoned(Q, t, 0).

% Damsel surviving a Minion guess due to droisoning.
abnormal_ability(Q, t) :-
    damsel_guess(Guesser, Q, t),
    role(Guesser, MinionRole, t, 0),
    minion_character(MinionRole),
    has_ability(Q, damsel, t, 0),
    externally_droisoned(Q, t, 0).

% Puzzlemaster learning the wrong outcome on a guess due to droisoning.
abnormal_ability(Q, t) :-
    puzzle_guess(Q, PDrunk, PLearns, t),
    has_ability(Q, puzzlemaster, t, 0),
    externally_droisoned(Q, t, 0),
    puzzle_drunk(PDrunk, Q, t),
    not demon(PLearns, t, 0).

abnormal_ability(Q, t) :-
    puzzle_guess(Q, PDrunk, PLearns, t),
    has_ability(Q, puzzlemaster, t, 0),
    externally_droisoned(Q, t, 0),
    not puzzle_drunk(PDrunk, Q, t),
    demon(PLearns, t, 0).

% Barber dying while droisoned (failing to trigger swap).
abnormal_ability(Q, t) :-
    night_order(t, O_b, barber),
    killed_at(Q, t, O_die),
    O_die >= 0, O_die < O_b,
    has_ability(Q, barber, t, O_die),
    externally_droisoned(Q, t, O_die).

% Poisoner failing to apply poison due to droisoning.
abnormal_ability(Q, t) :-
    points(Q, t, _),
    night_order(t, Order, poisoner),
    has_ability(Q, poisoner, t, Order),
    externally_droisoned(Q, t, Order).

% Devil's Advocate failing to save an executed target due to droisoning.
abnormal_ability(Q, t) :-
    day(t, 0),
    night_order(t - 1, O_prev, da),
    points(Q, t - 1, At),
    has_ability(Q, da, t - 1, O_prev),
    externally_droisoned(Q, t - 1, O_prev),
    executed(At, t, 0),
    killed_at(At, t, 0).

% Demons failing to kill/poison/win due to droisoning.
abnormal_ability(Q, t) :-
    has_ability(Q, vortox, t, Order),
    night_order(t, Order, vortox),
    points(Q, t, At),
    externally_droisoned(Q, t, Order),
    prev_tick(t, Order, PT, PO),
    alive(At, PT, PO),
    not monk_protected(At, t, Order).

abnormal_ability(Q, t) :-
    day(t, 0),
    has_ability(Q, vortox, t, 0),
    externally_droisoned(Q, t, 0),
    not executed(_, t, 0).

abnormal_ability(Q, t) :-
    has_ability(Q, lleech, t, Order),
    night_order(t, Order, lleech),
    not first_night_as_role(Q, lleech, t, Order),
    points(Q, t, At),
    externally_droisoned(Q, t, Order),
    prev_tick(t, Order, PT, PO),
    alive(At, PT, PO),
    not monk_protected(At, t, Order).

abnormal_ability(Q, t) :-
    lleech_host(Q, _, t, Order),
    night_order(t, Order, lleech),
    first_night_as_role(Q, lleech, t, Order),
    externally_droisoned(Q, t, Order).

abnormal_ability(Q, t) :-
    role(Q, lleech, t, Order),
    lleech_host(Q, Host, t, Order),
    killed_at(Host, t, Order),
    externally_droisoned(Q, t, Order),
    prev_tick(t, Order, PT, PO),
    alive(Q, PT, PO).

abnormal_ability(Q, t) :-
    has_ability(Q, pukka, t, Order),
    night_order(t, Order, pukka),
    points(Q, t, At),
    externally_droisoned(Q, t, Order),
    not monk_protected(At, t, Order).

abnormal_ability(Q, t) :-
    has_ability(Q, pukka, t, Order),
    night_order(t, Order, pukka),
    points(Q, t, _),
    externally_droisoned(Q, t, Order),
    prev_tick(t, Order, PT, PO),
    pukka_poisoned(At, PT, PO),
    alive(At, PT, PO),
    not monk_protected(At, t, Order).

correct_number(P, mathematician, t, Order, N) :-
    has_ability(P, mathematician, t, Order),
    night_order(t, Order, mathematician),
    N = #count { Q : abnormal_ability(Q, t), Q != P }.


% --- 5. Gambler (Townsfolk) ---
can_gamble(P, t) :-
    has_ability(P, gambler, t, Order),
    night_order(t, Order, gambler),
    t > 1.

try_kill(P, t, Order) :-
    has_ability(P, gambler, t, Order),
    night_order(t, Order, gambler),
    gambles(P, t, At, R),
    not role(At, R, t, Order),
    not droisoned(P, t, Order).

% --- 6. Undertaker (Townsfolk) ---
can_recieve_role(P, t) :-
    has_ability(P, undertaker, t, Order),
    night_order(t, Order, undertaker),
    correct_role(P, undertaker, t, Order, _).

correct_role(P, undertaker, t, Order, R) :-
    has_ability(P, undertaker, t, Order),
    killed_at(At, t, 0),
    role(At, R, t, 0).


% --- 7. Monk (Townsfolk) ---
can_point(P, At, t) :-
    has_ability(P, monk, t, Order),
    night_order(t, Order, monk),
    t > 1,
    player(At, _), P != At.


monk_protected(At, t, Order) :-
    points(M, t, At),
    night_order(t, I_monk, monk),
    Order > I_monk,
    has_ability(M, monk, t, Order),
    not droisoned(M, t, Order).


% --- 8. Lycanthrope (Townsfolk) ---
can_point(P, At, t) :-
    has_ability(P, lycanthrope, t, Order),
    night_order(t, Order, lycanthrope),
    t > 1,
    player(At, _),
    prev_tick(t, Order, PrevTime, PrevOrder), alive(At, PrevTime, PrevOrder).

lycan_killed(P, At, t, Order) :-
    has_ability(P, lycanthrope, t, Order),
    night_order(t, Order, lycanthrope),
    points(P, t, At),
    not evil(At).

try_kill(At, t, Order) :-
    lycan_killed(P, At, t, Order),
    not droisoned(P, t, Order).

immortal(P2, t, Order2) :-
    lycan_killed(P, At, t, Order1),
    dead(At, t, Order2),
    P2 != At,
    player(P2, _),
    tick(t, Order2),
    Order2 >= Order1.

% --- 9. Gossip (Townsfolk) ---
can_gossip(P, t) :-
    day(t, 0),
    has_ability(P, gossip, t, 0).

:- gossips(P, t), not can_gossip(P, t).

% Custom rule: Gossip always targets an alive player.
1 { gossip_kill(P, At, t, Order) : player(At), prev_tick(t, Order, PrevTime, PrevOrder), alive(At, PrevTime, PrevOrder) } 1 :-
    has_ability(P, gossip, t, Order),
    night_order(t, Order, gossip),
    gossips(P, t),
    gossip_was_true(P, t),
    not droisoned(P, t, Order).

try_kill(At, t, Order) :-
    gossip_kill(_, At, t, Order).


% --- 10. Fool (Townsfolk) ---
% (Fool spent_ability handled globally in helpers.lp)


% --- 11. Tea Lady (Townsfolk) ---
immortal(P_neighbor, t, Order) :-
    has_ability(P, tea_lady, t, Order),
    not droisoned(P, t, Order),
    % We need to use the previous tick, because otherwise you create a circular dependency.
    prev_tick(t, Order, PrevTime, PrevOrder),
    alive(S, PrevTime, PrevOrder), player(P, S),
    left_living_neighbour(S, L_seat, PrevTime, PrevOrder), player(L, L_seat), not evil(L),
    right_living_neighbour(S, R_seat, PrevTime, PrevOrder), player(R, R_seat), not evil(R),
    P_neighbor = (L; R).


% --- 12. Mayor (Townsfolk) ---
% Choose a player to kill instead of the Mayor (can be the Mayor themselves to not bounce)
1 { mayor_bounce(Mayor, At, t, Order) : player(At), prev_tick(t, Order, PrevTime, PrevOrder), alive(At, PrevTime, PrevOrder) } 1 :-
    try_kill(Mayor, t, Order),
    has_ability(Mayor, mayor, t, Order),
    not droisoned(Mayor, t, Order),
    night(t, Order).

% If the kill bounces to another player (At != Mayor):
% The Mayor becomes immortal for this stage to prevent their own death.
immortal(Mayor, t, Order) :-
    mayor_bounce(Mayor, At, t, Order),
    At != Mayor.

% The redirected target receives the try_kill instead.
try_kill(At, t, Order) :-
    mayor_bounce(Mayor, At, t, Order),
    At != Mayor.


% --- 13. Cannibal (Townsfolk) ---
% Track the most recently executed player who actually died.
% Updates at Night stage 1 (after Day's execution ends the day) so an execution cannot
% affect abilities evaluated during that same execution (e.g. Tea Lady).
execution_kill_today(t) :- killed_at(_, t, 0).

recent_executee(At, t, 1) :-
    killed_at(At, t, 0),
    night(t, 1).

recent_executee(At, t, 1) :-
    not execution_kill_today(t),
    recent_executee(At, t, 0),
    night(t, 1).

recent_executee(At, t, Order) :-
    recent_executee(At, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder),
    Order != 1.

has_ability(P, R, t, Order) :-
    has_ability(P, cannibal, t, Order),
    recent_executee(At, t, Order),
    not evil(At),
    role(At, R, t, Order),
    can_keep_ability(P, R, t, Order).

% If the Cannibal dies while holding an "even if dead" ability, they retain it.
cannibal_retained_ability(P, R, t, Order) :-
    has_ability(P, cannibal, PrevTime, PrevOrder),
    recent_executee(At, PrevTime, PrevOrder),
    not evil(At),
    role(At, R, PrevTime, PrevOrder),
    even_if_dead_ability(R),
    prev_tick(t, Order, PrevTime, PrevOrder),
    dead(P, PrevTime, PrevOrder),
    not spent_ability_in_prev_tick(P, R, t, Order).

cannibal_retained_ability(P, R, t, Order) :-
    cannibal_retained_ability(P, R, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder),
    not spent_ability_in_prev_tick(P, R, t, Order).

has_ability(P, R, t, Order) :-
    cannibal_retained_ability(P, R, t, Order).

% If the most recently killed executee is evil, the Cannibal is poisoned until a good
% player dies by execution, and the Storyteller may pretend they gained a Townsfolk ability.
droisoned(P, t, Order) :-
    has_ability(P, cannibal, t, Order),
    recent_executee(At, t, Order),
    evil(At).

1 { cannibal_fake_role(P, R, t, 1) : townsfolk_character(R), R != cannibal } 1 :-
    has_ability(P, cannibal, t, 1),
    recent_executee(At, t, 1),
    evil(At).

cannibal_fake_role(P, R, t, Order) :-
    cannibal_fake_role(P, R, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder),
    has_ability(P, cannibal, t, Order),
    recent_executee(At, t, Order),
    evil(At),
    Order != 1.

has_ability(P, R, t, Order) :-
    cannibal_fake_role(P, R, t, Order),
    can_keep_ability(P, R, t, Order).


% --- Damsel (Outsider) ---

#external damsel_guess(Guesser, Target, t) : player(Guesser, SG), player(Target, ST).

% Any minion guess spends the Damsel's ability for all players
spent_ability(P, damsel, t, 0) :-
    damsel_guess(Guesser, _, t),
    role(Guesser, MinionRole, t, 0),
    minion_character(MinionRole),
    role(P, damsel, t, 0).

% A minion guessing the damsel makes them lose.
player_loses(Target, t, 0) :-
    damsel_guess(Guesser, Target, t),
    role(Guesser, MinionRole, t, 0),
    minion_character(MinionRole),
    has_ability(Target, damsel, t, 0),
    not droisoned(Target, t, 0).

% --- Drunk (Outsider) ---

% Someone with the drunk *token* must think they have that ability.
drunk_fake_role(P, R, t, Order) :-
    drunk_token(R),
    role(P, drunk, t, Order).

% Someone with the drunk ability gains a new ability each day or when they first gain the drunk ability
1 { fresh_drunk_ability(P, R, t, 0) : townsfolk_character(R) } 1 :-
    not role(P, drunk, t, 0),
    has_ability(P, drunk, t, 0).

1 { fresh_drunk_ability(P, R, t, Order) : townsfolk_character(R) } 1 :-
    not role(P, drunk, t, Order),
    has_ability(P, drunk, t, Order),
    prev_tick(t, Order, PrevTime, PrevOrder),
    not has_ability(P, drunk, PrevTime, PrevOrder),
    Order > 0.

% Someone with the drunk ability persists with that ability for the rest of the night.
drunk_fake_role(P, R, t, Order) :-
    fresh_drunk_ability(P, R, t, Order).

drunk_fake_role(P, R, t, Order) :-
    not fresh_drunk_ability(P, _, t, Order),
    drunk_fake_role(P, R, t, Order - 1),
    tick(t, Order),
    Order > 0.

% The Drunk gains the ability of their fake role for that tick
has_ability(P, R, t, Order) :-
    drunk_fake_role(P, R, t, Order),
    can_keep_ability(P, R, t, Order).

% The Drunk is permanently droisoned while they have the Drunk ability
externally_droisoned(P, t, Order) :-
    has_ability(P, drunk, t, Order).
externally_droisoned(P, t, Order) :-
    role(P, drunk, t, Order).


% --- Puzzlemaster (Outsider) ---
% We create a custom puzzlemaster that can only drunk townsfolk.
1 { puzzle_drunk(P, Source, t) : player(P), townsfolk(P, t, 1) } 1 :-
    first_night_having_ability(Source, puzzlemaster, t, 1).

puzzle_drunk(P, Source, t) :-
    puzzle_drunk(P, Source, PrevTime),
    has_ability(Source, puzzlemaster, t, _),
    time(t), PrevTime = t - 1.

externally_droisoned(P, t, Order) :-
    puzzle_drunk(P, Source, t),
    has_ability(Source, puzzlemaster, t, Order),
    not droisoned(Source, t, Order).

valid_puzzle_guess(P, PDrunk, PLearns, t, Order) :-
    has_ability(P, puzzlemaster, t, Order),
    not droisoned(P, t, Order),
    day(t, Order),
    player(PDrunk), player(PLearns),
    puzzle_drunk(PDrunk, P, t),
    demon(PLearns, t, Order).

valid_puzzle_guess(P, PDrunk, PLearns, t, Order) :-
    has_ability(P, puzzlemaster, t, Order),
    not droisoned(P, t, Order),
    day(t, Order),
    player(PDrunk), player(PLearns),
    not puzzle_drunk(PDrunk, P, t),
    not demon(PLearns, t, Order).

% If the puzzlemaster is droisoned they can learn anything
valid_puzzle_guess(P, PDrunk, PLearns, t, Order) :-
    has_ability(P, puzzlemaster, t, Order),
    droisoned(P, t, Order),
    day(t, Order),
    player(PDrunk), player(PLearns).

% The puzzlemaster does not need to be alive to puzzle-guess. See the character reference.
:- puzzle_guess(P, PDrunk, PLearns, t), day(t, Order), not valid_puzzle_guess(P, PDrunk, PLearns, t, Order).

% The guess is once per game (even if used while droisoned), while the puzzle-drunk remains drunk.
spent_ability(P, puzzlemaster_guess, t, 0) :-
    puzzle_guess(P, _, _, t),
    has_ability(P, puzzlemaster, t, 0),
    day(t, 0).

:- puzzle_guess(P, _, _, t),
   spent_ability_in_prev_tick(P, puzzlemaster_guess, t, 0).

:- player(P), day(t, 0), 2 { puzzle_guess(P, _, _, t) }.

% --- Barber (Outsider) ---
#external barber_swap(D, P1, P2, t) : player(D, _), player(P1, _), player(P2, _).

barber_triggered(t, Order) :-
    night_order(t, Order, barber),
    killed_at(B, t, Order_die),
    Order_die >= 0, Order_die < Order,
    has_ability(B, barber, t, Order_die),
    not droisoned(B, t, Order_die).

:- barber_swap(_, _, _, t), not night_order(t, _, barber).
:- barber_swap(_, _, _, t), night_order(t, Order, barber), not barber_triggered(t, Order).
:- barber_swap(_, P1, P1, t).
:- barber_swap(D, _, _, t),
   night_order(t, Order, barber),
   prev_tick(t, Order, PrevT, PrevO),
   not demon(D, PrevT, PrevO).
:- barber_swap(D, _, _, t),
   night_order(t, Order, barber),
   prev_tick(t, Order, PrevT, PrevO),
   not alive(D, PrevT, PrevO).
% The Demon may swap themself, but not another Demon.
:- barber_swap(D, P1, _, t),
   P1 != D,
   night_order(t, Order, barber),
   prev_tick(t, Order, PrevT, PrevO),
   demon(P1, PrevT, PrevO).
:- barber_swap(D, _, P2, t),
   P2 != D,
   night_order(t, Order, barber),
   prev_tick(t, Order, PrevT, PrevO),
   demon(P2, PrevT, PrevO).
:- time(t), 2 { barber_swap(_, _, _, t) }.

change_role(P1, R2, t, Order) :-
    barber_swap(_, P1, P2, t),
    night_order(t, Order, barber),
    barber_triggered(t, Order),
    prev_tick(t, Order, PrevT, PrevO),
    role(P2, R2, PrevT, PrevO).

change_role(P2, R1, t, Order) :-
    barber_swap(_, P1, P2, t),
    night_order(t, Order, barber),
    barber_triggered(t, Order),
    prev_tick(t, Order, PrevT, PrevO),
    role(P1, R1, PrevT, PrevO).


% --- 7. Poisoner (Minion) ---
can_point(P, At, t) :-
    has_ability(P, poisoner, t, Order),
    night_order(t, Order, poisoner),
    player(At, _).

poisoner_poisoned(At, PSource, t, Order) :-
    points(PSource, t, At),
    night_order(t, Order, poisoner),
    has_ability(PSource, poisoner, t, Order),
    not droisoned(PSource, t, Order).

% Propagate tonight stage-to-stage (but not from Day)
poisoner_poisoned(At, PSource, t, Order) :-
    poisoner_poisoned(At, PSource, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder),
    PrevOrder > 0.

externally_droisoned(At, t, Order) :-
    poisoner_poisoned(At, PSource, t, Order),
    has_ability(PSource, poisoner, t, Order),
    not droisoned(PSource, t, Order).


% --- 8. DA (Minion) ---
can_point(P, At, t) :-
    has_ability(P, da, t, Order),
    night_order(t, Order, da),
    player(At, _),
    prev_tick(t, Order, PrevTime, PrevOrder), alive(At, PrevTime, PrevOrder).

:- role(P, da, t, Order), night_order(t, Order, da), points(P, t, At),
   role(P, da, t - 1, Order_prev), night_order(t - 1, Order_prev, da), points(P, t - 1, At).



immortal(At, t, 0) :-
    role(P, da, t - 1, Order),
    night_order(t - 1, Order, da),
    points(P, t - 1, At),
    has_ability(P, da, t - 1, Order),
    not droisoned(P, t - 1, Order),
    day(t, 0).


% --- Baron (Minion) ---


% --- Mastermind (Minion) ---


% --- 9. Pukka (Demon) ---
can_point(P, At, t) :-
    has_ability(P, pukka, t, Order),
    night_order(t, Order, pukka),
    player(At, _).

pukka_worn_off_at(At, t, Order) :-
    night_order(t, I_p, pukka),
    Order > I_p,
    role(P, pukka, t, Order),
    not points(P, t, At),
    player(At, _),
    Order = 1..8.

pukka_poisoned(At, t, Order) :-
    points(P, t, At),
    role(P, pukka, t, Order),
    night_order(t, Order, pukka),
    has_ability(P, pukka, t, Order),
    not droisoned(P, t, Order),
    not monk_protected(At, t, Order).

pukka_poisoned(At, t, Order) :-
    pukka_poisoned(At, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder),
    not pukka_worn_off_at(At, t, Order).

externally_droisoned(At, t, Order) :- pukka_poisoned(At, t, Order).

demon_kill_at(At, t, Order) :-
    role(PSource, pukka, t, Order),
    night_order(t, I_p, pukka),
    Order == I_p,
    points(PSource, t, _),
    has_ability(PSource, pukka, t, Order),
    not droisoned(PSource, t, Order),
    prev_tick(t, Order, PrevTime, PrevOrder),
    pukka_poisoned(At, PrevTime, PrevOrder),
    not monk_protected(At, t, Order).


% --- 10. Vortox (Demon) ---
can_point(P, At, t) :-
    has_ability(P, vortox, t, Order),
    night_order(t, Order, vortox),
    t > 1,
    player(At, _).

evil_win_condition(t, 0) :-
    day(t, 0),
    has_ability(V, vortox, t, 0),
    not droisoned(V, t, 0),
    not executed(_, t, 0).



demon_kill_at(At, t, Order) :-
    role(P, vortox, t, Order),
    night_order(t, I_v, vortox),
    Order == I_v,
    points(P, t, At),
    has_ability(P, vortox, t, Order),
    not droisoned(P, t, Order),
    not monk_protected(At, t, Order).


% --- 11. Lleech (Demon) ---
can_point(P, At, t) :-
    has_ability(P, lleech, t, Order),
    night_order(t, Order, lleech),
    player(At, _).



lleech_host(P, Host, t, Order) :-
    role(P, lleech, t, Order),
    points(P, t, Host),
    first_night_as_role(P, lleech, t, Order),
    night_order(t, Order, lleech).

% 1. Stage-to-stage tonight
lleech_host(P, Host, t, Order) :-
    lleech_host(P, Host, t, Order - 1),
    prev_tick(t, Order, t, Order - 1),
    Order > 1.

% 2. Night Stage 1 tonight connects to Day yesterday
lleech_host(P, Host, t, 1) :-
    lleech_host(P, Host, PrevTime, PrevOrder),
    prev_tick(t, 1, PrevTime, PrevOrder),
    t > 1.

% 3. Day today connects to Night today's end
lleech_host(P, Host, t, 0) :-
    lleech_host(P, Host, PrevTime, PrevOrder),
    prev_tick(t, 0, PrevTime, PrevOrder).

:- lleech_host(_, Host, t, Order), evil(Host).

externally_droisoned(Host, t, Order) :-
    lleech_host(P, Host, t, Order),
    has_ability(P, lleech, t, Order),
    not droisoned(P, t, Order).

immortal(P, t, Order) :-
    role(P, lleech, t, Order),
    not droisoned(P, t, Order),
    lleech_host(P, Host, t, Order),
    alive(Host, t, Order).

killed_at(P, t, Order) :-
    role(P, lleech, t, Order),
    prev_tick(t, Order, PrevTime, PrevOrder),
    alive(P, PrevTime, PrevOrder),
    lleech_host(P, Host, t, Order),
    not droisoned(P, t, Order),
    killed_at(Host, t, Order).

demon_kill_at(At, t, Order) :-
    has_ability(P, lleech, t, Order),
    night_order(t, I_l, lleech),
    Order == I_l,
    points(P, t, At),
    not droisoned(P, t, Order),
    not first_night_as_role(P, lleech, t, Order),
    not monk_protected(At, t, Order).

% Role propagation rules
role(P, R, 1, 1) :- starting_role(P, R), t = 1.

role(P, R, t, Order) :-
    role(P, R, PrevTime, PrevOrder),
    prev_tick(t, Order, PrevTime, PrevOrder),
    not change_role(P, _, t, Order).

role(P, R, t, Order) :-
    change_role(P, R, t, Order).
