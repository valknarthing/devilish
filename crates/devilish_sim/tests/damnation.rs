//! The end of a match: judgment and Damnations.

mod common;

use common::{load, play};
use devilish_sim::input::InputFrame as I;
use devilish_sim::world::STAGE_HALF;
use devilish_sim::{Action, Event, Phase, Rules, World};

const COMMAND: [(u32, u16); 6] = [
    (3, 0),
    (2, I::DOWN),
    (3, 0),
    (2, I::DOWN),
    (3, 0),
    (1, I::HP),
];

fn judgment(distance: i32) -> World {
    let defs = ["lucifer", "reaper"].map(load);
    let mut world = World::judgment(defs, Rules::default(), 0);
    world.state.fighters[0].x = -distance / 2;
    world.state.fighters[1].x = distance / 2;
    world
}

#[test]
fn damnation_runs_to_its_end() {
    let mut world = judgment(1400);
    let mut events = play(&mut world, &COMMAND, 0);
    assert!(events.contains(&Event::DamnationStart {
        winner: 0,
        index: 0
    }));
    assert_eq!(world.state.fighters[1].action, Action::Damned(0));
    events.extend(play(&mut world, &[(60, 0)], I::HP));
    let [a, b] = &world.state.fighters;
    assert_eq!(b.x - a.x, 820, "both stand on their marks");
    events.extend(play(&mut world, &[(500, 0)], 0));
    let beats = events
        .iter()
        .filter(|e| matches!(e, Event::DamnationBeat { .. }))
        .count();
    assert_eq!(beats, 4);
    assert_eq!(world.state.phase, Phase::MatchOver(Some(0)));
    assert_eq!(world.state.fighters[0].action, Action::Victory);
    assert_eq!(world.state.fighters[1].action, Action::Damned(0));
}

#[test]
fn marks_are_reached_in_both_corners() {
    for side in [-1, 1] {
        let mut world = judgment(1400);
        for fighter in &mut world.state.fighters {
            fighter.x += side * STAGE_HALF;
        }
        play(&mut world, &COMMAND, 0);
        play(&mut world, &[(60, 0)], 0);
        let [a, b] = &world.state.fighters;
        assert_eq!(b.x - a.x, 820);
        assert!(a.x.abs() < STAGE_HALF && b.x.abs() < STAGE_HALF);
    }
}

#[test]
fn wrong_distance_or_phase_does_nothing() {
    let damned = |events: Vec<Event>| {
        events
            .iter()
            .any(|e| matches!(e, Event::DamnationStart { .. }))
    };
    assert!(!damned(play(&mut judgment(3000), &COMMAND, 0)));
    let mut fight = common::duel("lucifer", "reaper", 1400);
    assert!(!damned(play(&mut fight, &COMMAND, 0)));
}
