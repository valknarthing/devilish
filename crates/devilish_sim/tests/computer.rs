//! Computer players, the endboss and complete Arcade runs.

mod common;

use std::collections::BTreeSet;

use common::{duel, load, play};
use devilish_sim::input::InputFrame as I;
use devilish_sim::{
    Action, Ai, Difficulty, Event, Ladder, Phase, Progress, ROSTER, Replay, Rules, Tally, World,
};

/// Plays a match between two computers. Returns the winner and all events.
fn watch(world: &mut World, skills: [u32; 2], seed: u64) -> (Option<usize>, Vec<Event>) {
    let mut players = [Ai::new(skills[0], seed), Ai::new(skills[1], seed + 7777)];
    let mut events = Vec::new();
    for _ in 0..60 * 99 * 6 {
        let inputs = [0, 1].map(|who| players[who].next(world, who));
        events.extend(world.step(inputs));
        if let Phase::MatchOver(winner) = world.state.phase {
            return (winner, events);
        }
    }
    panic!("the match never ended");
}

fn boss_fight(fighter: &str) -> World {
    let rules = Rules {
        boss: true,
        ..Rules::default()
    };
    World::new([load(fighter), load("devil")], rules)
}

#[test]
fn skill_decides() {
    let mut wins = 0;
    for seed in 0..40 {
        let id = ROSTER[seed as usize % 8];
        let mut world = common::match_of(id, id);
        wins += usize::from(watch(&mut world, [90, 5], seed).0 == Some(0));
    }
    assert!(wins >= 34, "the best computer only won {wins} of 40");
}

#[test]
fn computers_use_every_move() {
    for id in ROSTER {
        let def = load(id);
        let mut seen = BTreeSet::new();
        for seed in 0..120 {
            let mut world = World::new(
                [def.clone(), load(ROSTER[seed as usize % 8])],
                Rules::default(),
            );
            for event in watch(&mut world, [75, 60], seed).1 {
                if let Event::MoveStart { who: 0, index } | Event::Enhanced { who: 0, index } =
                    event
                {
                    seen.insert(index);
                }
            }
        }
        let unused: Vec<_> = (0..def.moves.len())
            .filter(|i| def.moves[*i].trigger.is_some() && !seen.contains(i))
            .map(|i| &def.moves[i].id)
            .collect();
        assert!(unused.is_empty(), "{id} never uses {unused:?}");
    }
}

#[test]
fn matches_against_computers_can_be_replayed() {
    let defs = [load("hel"), load("devil")];
    let rules = Rules {
        boss: true,
        health: [80, 100],
        ..Rules::default()
    };
    let mut world = World::new(defs.clone(), rules);
    let mut replay = Replay::new(&world);
    let mut players = [Ai::new(80, 1), Ai::new(60, 2)];
    for _ in 0..9000 {
        let inputs = [0, 1].map(|who| players[who].next(&world, who));
        replay.push(inputs);
        world.step(inputs);
    }
    replay.final_hash = world.state_hash();
    replay
        .verify(defs)
        .expect("no computer is needed to replay");
}

#[test]
fn the_endboss_rises_once_and_only_when_the_match_is_lost() {
    let mut world = boss_fight("hel");
    let fall = |world: &mut World| {
        while world.state.phase != Phase::Fight {
            world.step([I::NONE; 2]);
        }
        world.state.fighters[1].health = 0;
        world.step([I::NONE; 2])
    };
    let rises = |events: &[Event]| events.contains(&Event::Rise { who: 1 });
    assert!(!rises(&fall(&mut world)), "the first round ends normally");
    assert_eq!(world.state.wins, [1, 0]);
    assert!(rises(&fall(&mut world)), "the second life begins");
    let devil = &world.state.fighters[1];
    assert_eq!((devil.action, devil.enraged), (Action::Rise, true));
    assert!(devil.health > 0 && devil.health < world.defs[1].health);
    assert!(devil.invincible(&world.defs[1]));
    assert_eq!(world.state.phase, Phase::Fight);
    play(&mut world, &[(200, 0)], 0);
    assert!(world.state.fighters[1].neutral() && world.state.fighters[1].meter > 0);
    // Rage survives a lost round, but there is no third life.
    world.state.fighters[0].health = 0;
    world.step([I::NONE; 2]);
    assert!(!rises(&fall(&mut world)));
    assert!(world.state.fighters[1].enraged);
    assert_eq!(world.state.phase, Phase::Judgment(0));
}

#[test]
fn the_endboss_also_rises_when_time_runs_out() {
    let mut world = boss_fight("queen");
    while world.state.phase != Phase::Fight {
        world.step([I::NONE; 2]);
    }
    world.state.wins = [1, 0];
    world.state.fighters[1].health = 50;
    world.state.clock = 1;
    let events = world.step([I::NONE; 2]);
    assert_eq!(events, [Event::Rise { who: 1 }]);
    assert_eq!(world.state.phase, Phase::Fight);
    assert_eq!(world.state.clock, world.rules.round_seconds * 60);
    // The second time it is over.
    world.state.fighters[1].health = 50;
    world.state.clock = 1;
    world.step([I::NONE; 2]);
    assert_eq!(world.state.phase, Phase::Judgment(0));
}

#[test]
fn computers_break_out_of_combos() {
    let breakers = |seed| {
        let mut world = duel("lucifer", "hel", 2000);
        let (_, events) = watch(&mut world, [100, 100], seed);
        let broke = |e: &&Event| matches!(e, Event::Breaker { .. });
        events.iter().filter(broke).count()
    };
    assert!((0..40).map(breakers).sum::<usize>() > 0);
}

#[test]
fn only_the_boss_rule_gives_a_second_life() {
    let mut world = duel("hel", "devil", 2000);
    world.state.wins = [1, 0];
    world.state.fighters[1].health = 0;
    world.step([I::NONE; 2]);
    assert_eq!(world.state.phase, Phase::Judgment(0));
}

#[test]
fn rage_hits_harder() {
    let damage = |enraged| {
        let mut world = boss_fight("hel");
        while world.state.phase != Phase::Fight {
            world.step([I::NONE; 2]);
        }
        world.state.fighters[0].x = -450;
        world.state.fighters[1].x = 450;
        world.state.fighters[1].enraged = enraged;
        let before = world.state.fighters[0].health;
        for frame in 0..40 {
            world.step([I::NONE, I(if frame == 3 { I::HP } else { 0 })]);
        }
        before - world.state.fighters[0].health
    };
    let (calm, angry) = (damage(false), damage(true));
    assert!(calm > 0);
    assert_eq!(angry, calm * 115 / 100);
}

#[test]
fn rounds_can_start_with_less_health() {
    let rules = Rules {
        health: [40, 100],
        rounds_to_win: 1,
        ..Rules::default()
    };
    let mut world = World::new([load("hel"), load("lord")], rules);
    let full = world.defs[0].health;
    assert_eq!(world.state.fighters[0].health, full * 40 / 100);
    while world.state.phase != Phase::Fight {
        world.step([I::NONE; 2]);
    }
    world.state.fighters[1].health = 0;
    world.step([I::NONE; 2]);
    assert_eq!(world.state.phase, Phase::Judgment(0), "one round is enough");
}

#[test]
fn points_reward_good_fighting() {
    let mut world = duel("lucifer", "reaper", 900);
    let mut tally = Tally::default();
    world.state.fighters[1].health = 10;
    for frame in 0..60 {
        let bits = if frame == 2 { I::LP } else { 0 };
        let events = world.step([I(bits), I::NONE]);
        tally.observe(0, &world, &events);
    }
    assert!(tally.damage > 0);
    assert_eq!(tally.first_blood, 500);
    assert_eq!(tally.untouched, 5000);
    assert_eq!(tally.time, 50 * (world.state.clock / 60));
    let sum: u32 = tally.lines().map(|line| line.1).sum();
    assert_eq!(tally.total(Difficulty::Torment.bonus()), 2 * sum);
}

/// The whole way: seven fighters climb the ladder, then the Devil can be played.
#[test]
fn arcade_can_be_finished_and_frees_the_devil() {
    let mut progress = Progress::default();
    for (number, fighter) in Progress::keepers().enumerate() {
        assert!(!progress.devil_free());
        let mut ladder = Ladder::new(fighter, Difficulty::Penance, number as u64);
        let mut seed = 0;
        loop {
            seed += 1;
            assert!(seed < 200, "{fighter} is stuck at {}", ladder.opponent());
            let rules = Rules {
                boss: ladder.at_boss(),
                ..Rules::default()
            };
            let defs = [load(fighter), load(ladder.opponent())];
            let mut world = World::new(defs, rules);
            let (winner, events) = watch(&mut world, [70, ladder.skill()], seed);
            if winner != Some(0) {
                ladder.continue_run();
                continue;
            }
            if ladder.at_boss() {
                assert!(events.contains(&Event::Rise { who: 1 }));
            }
            if ladder.win(1000) {
                break;
            }
        }
        assert_eq!(progress.clear(fighter), number == 6);
    }
    assert!(progress.devil_free());
}
