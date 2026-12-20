//! Properties that must hold for any input.

mod common;

use common::{Masher, load, match_of};
use devilish_sim::world::{MAX_DISTANCE, STAGE_HALF};
use devilish_sim::{Action, Event, Phase, Replay, Rules, World};

const PAIRS: [(&str, &str); 16] = [
    ("harpy", "devil"),
    ("harpy", "harpy"),
    ("queen", "harpy"),
    ("devil", "marquis"),
    ("devil", "reaper"),
    ("queen", "marquis"),
    ("marquis", "hel"),
    ("lord", "queen"),
    ("marquis", "marquis"),
    ("lucifer", "reaper"),
    ("hel", "lord"),
    ("lord", "lucifer"),
    ("reaper", "hel"),
    ("lord", "lord"),
    ("reaper", "reaper"),
    ("lucifer", "lucifer"),
];

#[test]
fn random_matches_stay_sane_and_end() {
    let mut finished = 0;
    let mut seen = std::collections::BTreeMap::<String, u32>::new();
    let mut longest = 0;
    for seed in 0..60 {
        let (a, b) = PAIRS[seed as usize % PAIRS.len()];
        let mut world = match_of(a, b);
        let mut mashers = [Masher::new(seed), Masher::new(seed + 1000)];
        // Five full rounds plus pauses.
        for _ in 0..60 * 99 * 6 {
            for event in world.step(mashers.each_mut().map(Masher::next)) {
                if let Event::Hit { combo, .. } = event {
                    longest = longest.max(combo);
                }
                let name = format!("{event:?}");
                let name = name.split([' ', '{']).next().unwrap_or_default().to_owned();
                *seen.entry(name).or_default() += 1;
            }
            let s = &world.state;
            for (who, f) in s.fighters.iter().enumerate() {
                let half = world.defs[who].push_half;
                assert!(
                    f.x.abs() <= STAGE_HALF - half,
                    "seed {seed}: left the arena"
                );
                assert!((0..6000).contains(&f.y), "seed {seed}: height {}", f.y);
                assert!((0..=world.defs[who].health).contains(&f.health));
                assert!((0..=300).contains(&f.meter));
                assert!(f.combo_hits <= 25, "seed {seed}: endless combo");
                assert!(f.facing.abs() == 1);
            }
            assert!((s.fighters[0].x - s.fighters[1].x).abs() <= MAX_DISTANCE + 1);
            assert!(s.projectiles.len() <= 2);
            if matches!(s.phase, Phase::MatchOver(_)) {
                finished += 1;
                break;
            }
        }
    }
    assert_eq!(finished, 60, "every match must end");
    println!("longest combo: {longest}, events: {seen:#?}");
    // Random play must reach every rule, otherwise this test proves nothing.
    for event in [
        "Hit",
        "Blocked",
        "Armored",
        "ThrowStart",
        "ThrowTech",
        "Breaker",
        "Enhanced",
        "Jump",
        "ProjectileSpawn",
        "ProjectileClash",
        "Crash",
        "Judgment",
        "RoundEnd",
        "MatchEnd",
    ] {
        assert!(seen.contains_key(event), "{event} never happened");
    }
}

#[test]
fn replays_reproduce_the_match() {
    for seed in 0..10 {
        let mut world = match_of("lucifer", "reaper");
        let mut replay = Replay::new(&world);
        let mut mashers = [Masher::new(seed), Masher::new(seed + 99)];
        for _ in 0..6000 {
            let inputs = mashers.each_mut().map(Masher::next);
            replay.push(inputs);
            world.step(inputs);
        }
        replay.final_hash = world.state_hash();
        let defs = [load("lucifer"), load("reaper")];
        replay
            .verify(defs.clone())
            .expect("same inputs, same match");
        replay.inputs[5].0 += 1;
        assert!(
            replay.verify(defs).is_err(),
            "a changed recording must be noticed"
        );
    }
}

/// Swapping sides and mirroring all inputs must mirror the match exactly. Any difference means
/// one side has an advantage.
#[test]
fn both_sides_are_equal() {
    for seed in 0..160 {
        let (a, b) = PAIRS[seed as usize % PAIRS.len()];
        let defs = [load(a), load(b)];
        let mut world = World::new(defs.clone(), Rules::default());
        let [a, b] = defs;
        let mut mirror = World::new([b, a], Rules::default());
        let mut mashers = [Masher::new(seed), Masher::new(seed + 500)];
        for tick in 0..8000 {
            let [p1, p2] = mashers.each_mut().map(Masher::next);
            world.step([p1, p2]);
            mirror.step([p2.mirrored(), p1.mirrored()]);
            for who in 0..2 {
                let (f, m) = (&world.state.fighters[who], &mirror.state.fighters[1 - who]);
                assert_eq!(
                    (f.x, f.y, f.facing, f.health, f.meter, f.action, f.frame),
                    (-m.x, m.y, -m.facing, m.health, m.meter, m.action, m.frame),
                    "seed {seed}, tick {tick}, fighter {who}"
                );
            }
        }
    }
}

/// The reference value is checked on Linux and Windows in CI. Update it when the rules or the
/// fighters change on purpose: the failing test prints the new one.
#[test]
fn all_platforms_compute_the_same_match() {
    let mut world = match_of("lucifer", "reaper");
    let mut mashers = [Masher::new(7), Masher::new(8)];
    for _ in 0..5000 {
        world.step(mashers.each_mut().map(Masher::next));
    }
    let expected = include_str!("reference_hash.txt").trim();
    assert_eq!(format!("{:016x}", world.state_hash()), expected);
}

#[test]
fn idle_fighters_do_nothing() {
    let mut world = match_of("lucifer", "reaper");
    for _ in 0..600 {
        world.step([Default::default(); 2]);
    }
    assert!(
        world
            .state
            .fighters
            .iter()
            .all(|f| f.action == Action::Idle)
    );
}

/// Searches for endless or overpowered combos: an attacker strings random real moves together as
/// fast as possible while the victim stands in the corner and does nothing.
#[test]
fn no_combo_is_endless_or_lethal() {
    for id in [
        "lucifer", "reaper", "hel", "lord", "queen", "marquis", "harpy", "devil",
    ] {
        let def = load(id);
        let scripts: Vec<_> = def.moves.iter().filter_map(common::script_for).collect();
        let mut rng = devilish_sim::rng::Rng::new(42);
        let (mut most_hits, mut most_damage) = (0, 0);
        for trial in 0..4000 {
            let mut world = common::duel(id, "reaper", 900);
            world.state.fighters[1].x = STAGE_HALF - 300;
            world.state.fighters[0].x = STAGE_HALF - 1300;
            world.state.fighters[0].meter = if trial % 2 == 0 { 0 } else { 300 };
            // Two or three moves per trial, repeated: that is what an infinite looks like.
            let count = 2 + rng.below(3) as usize;
            let picks: Vec<_> = (0..count)
                .map(|_| rng.below(scripts.len() as u32) as usize)
                .collect();
            let wait = rng.below(14);
            'trial: for round in 0..12 {
                let mut inputs = scripts[picks[round % count]].clone();
                inputs.extend(std::iter::repeat_n(0, wait as usize));
                if rng.chance(25) {
                    inputs.extend([devilish_sim::InputFrame::UP; 6]);
                }
                for bits in inputs {
                    world.step([devilish_sim::InputFrame(bits), Default::default()]);
                    let victim = &world.state.fighters[1];
                    most_hits = most_hits.max(victim.combo_hits);
                    most_damage = most_damage.max(victim.combo_damage);
                    if world.state.phase != Phase::Fight {
                        break 'trial;
                    }
                }
            }
        }
        println!("{id}: {most_hits} hits, {most_damage} damage");
        assert!(most_hits > 3, "the search finds no combos at all");
        assert!(most_hits <= 12, "{id}: {most_hits} hit combo");
        // Full meter included. Nobody dies from one mistake.
        assert!(most_damage <= 650, "{id}: {most_damage} damage");
    }
}
