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
    let hit = &def_move(&world, "riposte_hit").hits[0];
    let healed = hit.damage * hit.heal / 100;
    assert!(healed > 0);
    assert_eq!(world.state.fighters[0].health, 500 + healed);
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
    for low in [true, false] {
        let mut world = duel("lord", "reaper", 900);
        let full = world.defs[0].health;
        let damage = def_move(&world, "drain").throw.unwrap().damage;
        let before = if low { 400 } else { full - 20 };
        let after = (before + damage).min(full);
        world.state.fighters[0].health = before;
        play(&mut world, &[(2, D), (2, L), (1, L | I::LP), (120, 0)], 0);
        assert_eq!(world.state.fighters[0].health, after);
    }
}

fn def_move<'a>(world: &'a World, id: &str) -> &'a devilish_sim::MoveDef {
    let def = &world.defs[0];
    &def.moves[def.find(id).unwrap()]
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

#[test]
fn blocked_dives_never_leave_the_attacker_first_to_act() {
    for (id, dive) in [
        ("lucifer", "falling_star"),
        ("lucifer", "falling_star_ex"),
        ("harpy", "dive"),
        ("harpy", "dive_ex"),
    ] {
        let mut tested = 0;
        for gap in [900, 1300, 1700] {
            for wait in [8, 14, 20, 26] {
                let mut world = duel(id, "reaper", gap);
                play(&mut world, &[(5, I::UP), (wait, 0)], I::BLOCK);
                if world.state.fighters[0].action != Action::Jump {
                    continue;
                }
                let index = world.defs[0].find(dive).unwrap();
                world.state.fighters[0].set(Action::Attack(index));
                let mut blocked = false;
                for _ in 0..120 {
                    let events = world.step([I::NONE, I(I::BLOCK)]);
                    blocked |= events.iter().any(|e| matches!(e, Event::Blocked { .. }));
                    let [attacker, defender] = &world.state.fighters;
                    if blocked && defender.neutral() {
                        tested += 1;
                        break;
                    }
                    assert!(!(blocked && attacker.neutral()), "{dive}: {gap}, {wait}");
                }
            }
        }
        assert!(tested > 4, "{dive} was blocked {tested} times");
    }
}

#[test]
fn a_second_projectile_waits_for_the_first() {
    let mut world = duel("lucifer", "reaper", 5000);
    world.state.fighters[0].meter = 300;
    let index = world.defs[0].find("morningstar").unwrap();
    let cast = [(2, I::DOWN), (1, 0), (2, I::RIGHT), (1, I::RIGHT | I::LP)];
    let started = |events: Vec<Event>| events.contains(&Event::MoveStart { who: 0, index });
    assert!(started(play(&mut world, &cast, 0)));
    while !world.state.fighters[0].neutral() {
        world.step([I::NONE; 2]);
    }
    if world.state.projectiles.is_empty() {
        // Keeps one in flight, whatever its speed.
        play(&mut world, &cast, 0);
        play(&mut world, &[(16, 0)], 0);
    }
    assert_eq!(world.state.projectiles.len(), 1);
    world.state.projectiles[0].x = -5000;
    world.state.fighters[0].set(Action::Idle);
    let meter = world.state.fighters[0].meter;
    let mut events = play(&mut world, &cast, 0);
    events.extend(play(&mut world, &[(2, I::BLOCK)], 0));
    assert!(!started(events), "the punch comes out instead");
    assert_eq!(world.state.fighters[0].meter, meter);
}

#[test]
fn only_the_harpy_jumps_again_in_the_air() {
    let jumps = |id: &str| {
        let mut world = duel(id, "reaper", 3000);
        // Holding up must not trigger it, and there is only one extra jump.
        let script = [(16, I::UP), (2, 0), (2, I::UP), (2, 0), (2, I::UP), (2, 0)];
        let events = play(&mut world, &script, 0);
        let count = events
            .iter()
            .filter(|e| matches!(e, Event::Jump { who: 0 }))
            .count();
        play(&mut world, &[(120, 0)], 0);
        assert_eq!(world.state.fighters[0].y, 0);
        assert_eq!(world.state.fighters[0].air_jumps, 0);
        count
    };
    assert_eq!(jumps("harpy"), 2);
    assert_eq!(jumps("lucifer"), 1);
}

#[test]
fn sky_snatch_grabs_only_in_the_air_and_can_be_broken() {
    let command = [(2, D), (2, R), (1, R | I::LP)];
    let snatch = |p2_jump: u16| {
        let mut world = duel("harpy", "reaper", 900);
        play(&mut world, &[(1, I::UP), (12, 0)], p2_jump);
        let mut events = play(&mut world, &command, 0);
        events.extend(play(&mut world, &[(12, 0)], 0));
        (world, events)
    };
    let grab = Event::ThrowStart { attacker: 0 };
    assert!(!snatch(0).1.contains(&grab), "standing opponents are safe");

    let (mut world, events) = snatch(I::UP);
    assert!(events.contains(&grab));
    assert!(world.state.fighters[1].y > 0);
    assert_eq!(world.state.fighters[0].y, world.state.fighters[1].y);
    let mut broken = world.clone();
    play(&mut world, &[(90, 0)], 0);
    let snatch = &world.defs[0].moves[world.defs[0].find("snatch").unwrap()];
    let left = world.defs[1].health - snatch.throw.unwrap().damage;
    assert_eq!(world.state.fighters[1].health, left);
    assert!(world.state.fighters.iter().all(|f| f.y == 0));

    let events = play(&mut broken, &[(2, 0)], I::THROW);
    if events.contains(&Event::ThrowTech) {
        play(&mut broken, &[(90, 0)], 0);
        assert!(broken.state.fighters.iter().all(|f| f.y == 0));
    }
}

#[test]
fn trident_throw_passes_over_crouching_fighters() {
    let script = [(2, D), (2, R), (1, R | I::LP), (60, 0)];
    let hit = |defence| struck(&play(&mut duel("devil", "reaper", 2600), &script, defence));
    assert!(hit(0));
    assert!(!hit(D));
}

#[test]
fn infernal_charge_runs_through_one_attack() {
    let mut world = duel("devil", "lucifer", 1000);
    play(&mut world, &[(2, D), (2, L), (1, L | I::HP), (1, 0)], 0);
    let events = play(&mut world, &[(1, 0)], I::LP);
    let events = [events, play(&mut world, &[(40, 0)], 0)].concat();
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Armored { attacker: 1, .. }))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Hit { attacker: 0, .. }))
    );
}
