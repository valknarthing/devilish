//! The end of a match: judgment and Damnations.

mod common;

use common::{load, play};
use devilish_sim::data::Dir;
use devilish_sim::input::InputFrame as I;
use devilish_sim::world::STAGE_HALF;
use devilish_sim::{Action, Event, Phase, ROSTER, Rules, World};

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

#[test]
fn every_finisher_works_against_everyone() {
    let bits = |dir: Dir| match dir {
        Dir::Up => I::UP,
        Dir::Down => I::DOWN,
        Dir::Forward => I::RIGHT,
        Dir::Back => I::LEFT,
    };
    for winner in ROSTER {
        let count = load(winner).finishers().count();
        assert_eq!(count, 3, "{winner}: two Damnations and the stage kill");
        for victim in ROSTER {
            for index in 0..count {
                let mut world = World::judgment([winner, victim].map(load), Rules::default(), 0);
                let scene = world.defs[0].finisher(index).clone();
                // At both ends of the stage.
                let middle = (scene.range.0 + scene.range.1) / 2;
                let wall = STAGE_HALF - 400;
                let left = if victim < winner {
                    -wall
                } else {
                    wall - middle
                };
                world.state.fighters[0].x = left;
                world.state.fighters[1].x = left + middle;
                let mut script = vec![(30, 0)];
                for &dir in &scene.trigger.motion {
                    script.extend([(1, 0), (2, bits(dir))]);
                }
                script.extend([(1, 0), (1, 1 << (4 + scene.trigger.button as u16))]);
                script.push((u32::from(scene.total) + 60, 0));
                let events = play(&mut world, &script, 0);
                let name = format!("{winner} against {victim}: {}", scene.id);
                let start = Event::DamnationStart { winner: 0, index };
                assert!(events.contains(&start), "{name} does not start");
                let beats = events
                    .iter()
                    .filter(|event| matches!(event, Event::DamnationBeat { .. }));
                assert_eq!(beats.count(), scene.beats.len(), "{name}");
                assert_eq!(world.state.phase, Phase::MatchOver(Some(0)), "{name}");
                assert!(world.state.fighters.iter().all(|f| f.x.abs() <= STAGE_HALF));
            }
        }
    }
}
