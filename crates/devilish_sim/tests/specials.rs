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
