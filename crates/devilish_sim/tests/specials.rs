//! Rules that only some fighters use: cold, stolen life, answers and steps through space.

mod common;

use common::{duel, play};
use devilish_sim::input::InputFrame as I;
use devilish_sim::world::STAGE_HALF;
use devilish_sim::{Action, Event, World};

const D: u16 = I::DOWN;
const L: u16 = I::LEFT;
const R: u16 = I::RIGHT;

fn attack(world: &World, who: usize) -> Option<&str> {
    match world.state.fighters[who].action {
        Action::Attack(i) => Some(&world.defs[who].moves[i].id),
        _ => None,
    }
}

#[test]
fn frost_halves_the_walking_speed_for_a_while() {
    let walked = |world: &mut World| {
        let before = world.state.fighters[1].x;
        play(world, &[(20, 0)], R);
        world.state.fighters[1].x - before
    };
    let normal = walked(&mut duel("hel", "lucifer", 3000));
    let mut world = duel("hel", "lucifer", 3000);
    play(&mut world, &[(2, D), (2, R), (1, R | I::LP), (110, 0)], 0);
    assert!(world.state.fighters[1].slowed > 0);
    assert_eq!(walked(&mut world), normal / 2);
    play(&mut world, &[(200, 0)], 0);
    assert_eq!(world.state.fighters[1].slowed, 0);
    assert_eq!(walked(&mut world), normal);
}

#[test]
fn grave_hands_erupt_at_a_distance_and_must_be_blocked_low() {
    let script = [(2, D), (2, L), (1, L | I::LK), (70, 0)];
    let hit = |gap: i32, defence: u16| {
        let mut world = duel("hel", "reaper", gap);
        let events = play(&mut world, &script, defence);
        events.iter().any(|e| matches!(e, Event::Hit { .. }))
    };
    assert!(hit(2300, 0));
    assert!(hit(2300, I::BLOCK));
    assert!(!hit(2300, I::BLOCK | D));
    assert!(!hit(1000, 0), "too close");
    assert!(!hit(3900, 0), "too far");
}

#[test]
fn riposte_answers_strikes_without_damage_and_heals() {
    let mut world = duel("lord", "lucifer", 900);
    world.state.fighters[0].health = 500;
    play(&mut world, &[(2, D), (2, L), (1, L | I::HP)], 0);
    let mut events = play(&mut world, &[(1, 0)], I::LP);
    events.extend(play(&mut world, &[(12, 0)], 0));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Countered { who: 0, .. }))
    );
    assert_eq!(world.state.fighters[0].health, 500, "the strike is caught");
    events.extend(play(&mut world, &[(40, 0)], 0));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Hit { attacker: 0, .. }))
    );
    assert_eq!(world.state.fighters[0].health, 548, "40% of 120");
}

#[test]
fn riposte_loses_to_throws_and_projectiles() {
    let stance = [(2, D), (2, L), (1, L | I::HP)];
    // Entering the command takes a short step back.
    let mut world = duel("lord", "lucifer", 700);
    play(&mut world, &stance, 0);
    let events = play(&mut world, &[(20, 0)], I::THROW);
    assert!(events.contains(&Event::ThrowStart { attacker: 1 }));

    let mut world = duel("hel", "lord", 2000);
    play(&mut world, &[(2, D), (2, R), (1, R | I::LP), (14, 0)], 0);
    play(&mut world, &[(2, 0)], D);
    play(&mut world, &[(2, 0)], R);
    play(&mut world, &[(1, 0)], R | I::HP);
    assert_eq!(attack(&world, 1), Some("riposte"));
    let events = play(&mut world, &[(30, 0)], 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Hit { attacker: 0, .. }))
    );
}

#[test]
fn bat_step_appears_behind_and_stays_in_the_arena() {
    let step = [(2, D), (2, R), (1, R | I::LK), (14, 0)];
    let mut world = duel("lord", "reaper", 1500);
    play(&mut world, &step, 0);
    let [a, b] = &world.state.fighters;
    assert_eq!(a.x, b.x + 900);
    assert_eq!(a.facing, -1);

    // No room behind an opponent at the wall.
    let mut world = duel("lord", "reaper", 1500);
    let wall = STAGE_HALF - world.defs[1].push_half;
    world.state.fighters[1].x = wall;
    world.state.fighters[0].x = wall - 1500;
    play(&mut world, &step, 0);
    assert_eq!(world.state.fighters[0].x, wall - 900);
}

#[test]
fn drain_heals_all_damage_up_to_full_health() {
    for (before, after) in [(400, 510), (1000, 1020)] {
        let mut world = duel("lord", "reaper", 900);
        world.state.fighters[0].health = before;
        play(&mut world, &[(2, D), (2, L), (1, L | I::LP), (120, 0)], 0);
        assert_eq!(world.state.fighters[0].health, after);
    }
}

fn struck(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::Hit { .. }))
}

#[test]
fn ruby_spikes_cross_the_floor_and_must_be_blocked_low() {
    let script = [(2, D), (2, R), (1, R | I::LK), (60, 0)];
    let hit = |defence| struck(&play(&mut duel("queen", "reaper", 2600), &script, defence));
    assert!(hit(0));
    assert!(hit(I::BLOCK));
    assert!(!hit(I::BLOCK | D));
}

#[test]
fn royal_decree_stuns_whoever_stands() {
    let script = [(2, L), (2, R), (1, R | I::HP), (72, 0)];
    let mut world = duel("queen", "reaper", 1800);
    assert!(struck(&play(&mut world, &script, 0)));
    // The Queen can act again while the victim still cannot.
    assert_eq!(world.state.fighters[0].action, Action::Idle);
    assert!(matches!(world.state.fighters[1].action, Action::HitStun(_)));
    assert!(!struck(&play(
        &mut duel("queen", "reaper", 1800),
        &script,
        D
    )));
}

#[test]
fn masque_dodges_and_attacks_high_or_low() {
    let masque = [(2, D), (2, L), (1, L | I::LK), (4, 0)];
    let mut world = duel("marquis", "lucifer", 900);
    play(&mut world, &masque, 0);
    assert_eq!(attack(&world, 0), Some("masque"));
    assert!(!struck(&play(&mut world, &[(8, 0)], I::LP)));

    for (button, id, weak) in [
        (I::LP, "masque_high", I::BLOCK | D),
        (I::LK, "masque_low", I::BLOCK),
    ] {
        let mut world = duel("marquis", "reaper", 900);
        play(&mut world, &masque, weak);
        play(&mut world, &[(8, 0), (1, button)], weak);
        assert_eq!(attack(&world, 0), Some(id));
        assert!(struck(&play(&mut world, &[(30, 0)], weak)), "{id}");
    }
}

#[test]
fn trades_at_the_wall_push_both_sides_alike() {
    let result = |swapped: bool| {
        let mut world = if swapped {
            duel("hel", "marquis", 900)
        } else {
            duel("marquis", "hel", 900)
        };
        let wall = STAGE_HALF - 260;
        let side = if swapped { -1 } else { 1 };
        let (near, far) = if swapped { (1, 0) } else { (0, 1) };
        world.state.fighters[far].x = side * wall;
        world.state.fighters[near].x = side * (wall - 750);
        // Both attacks land in the same frame.
        let startup = |w: &World, who: usize| {
            let def = &w.defs[who];
            i32::from(def.moves[def.find("lp").unwrap()].hits[0].from)
        };
        let lead = startup(&world, near) - startup(&world, far);
        let mut hits = 0;
        for tick in 0..60 {
            let mut inputs = [I::NONE; 2];
            for (who, start) in [(near, 5), (far, 5 + lead)] {
                if tick == start {
                    inputs[who] = I(I::LP);
                }
            }
            let events = world.step(inputs);
            hits = hits.max(
                events
                    .iter()
                    .filter(|e| matches!(e, Event::Hit { .. }))
                    .count(),
            );
        }
        assert_eq!(hits, 2, "not a trade");
        [near, far].map(|who| world.state.fighters[who].x * side)
    };
    assert_eq!(result(false), result(true));
}
