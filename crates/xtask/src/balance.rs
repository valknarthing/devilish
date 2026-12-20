//! Matches between computer players, without graphics.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use devilish_sim::{Ai, Difficulty, Event, FPS, FighterDef, Phase, Rules, World};

/// Outcome of a match.
#[derive(Clone, Copy, Default)]
struct Outcome {
    winner: Option<usize>,
    seconds: u32,
    rounds: u32,
    time_outs: u32,
    damned: bool,
}

fn fight(defs: [Arc<FighterDef>; 2], skills: [u32; 2], seed: u64) -> Outcome {
    let mut world = World::new(defs, Rules::default());
    let mut players = [
        Ai::new(skills[0], 2 * seed + 1),
        Ai::new(skills[1], 2 * seed + 2),
    ];
    let mut outcome = Outcome::default();
    loop {
        let inputs = [0, 1].map(|who| players[who].next(&world, who));
        for event in world.step(inputs) {
            match event {
                Event::RoundEnd { time_out, .. } => {
                    outcome.rounds += 1;
                    outcome.time_outs += u32::from(time_out);
                    outcome.seconds += 99 - world.state.clock / FPS;
                }
                Event::DamnationStart { .. } => outcome.damned = true,
                _ => {}
            }
        }
        if let Phase::MatchOver(winner) = world.state.phase {
            outcome.winner = winner;
            return outcome;
        }
    }
}

/// Runs all jobs on half of the processor cores.
fn run<T: Sync>(jobs: &[T], task: impl Fn(&T) -> Outcome + Sync) -> Vec<Outcome> {
    let workers = thread::available_parallelism()
        .map_or(4, |n| n.get() / 2)
        .max(1);
    let next = AtomicUsize::new(0);
    let mut results = vec![Outcome::default(); jobs.len()];
    let parts: Vec<Vec<(usize, Outcome)>> = thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(|| {
                    let mut own = Vec::new();
                    loop {
                        let index = next.fetch_add(1, Ordering::Relaxed);
                        let Some(job) = jobs.get(index) else {
                            return own;
                        };
                        own.push((index, task(job)));
                    }
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("a match crashed"))
            .collect()
    });
    for (index, outcome) in parts.into_iter().flatten() {
        results[index] = outcome;
    }
    results
}

/// Every fighter against every other one.
pub fn pairings(matches: u32, skill: u32) -> Result<(), String> {
    let fighters = crate::fighters()?;
    let count = fighters.len();
    let mut jobs = Vec::new();
    for a in 0..count {
        for b in 0..count {
            if a != b {
                // Both sides of the screen are played equally often.
                jobs.extend((0..matches / 2).map(|seed| (a, b, u64::from(seed))));
            }
        }
    }
    let results = run(&jobs, |&(a, b, seed)| {
        let defs = [fighters[a].clone(), fighters[b].clone()];
        fight(defs, [skill; 2], seed + (a * 100 + b * 10_000) as u64)
    });
    let mut wins = vec![vec![0.0_f64; count]; count];
    for (&(a, b, _), outcome) in jobs.iter().zip(&results) {
        match outcome.winner {
            Some(0) => wins[a][b] += 1.0,
            Some(_) => wins[b][a] += 1.0,
            None => {
                wins[a][b] += 0.5;
                wins[b][a] += 0.5;
            }
        }
    }
    let played = f64::from(matches / 2 * 2);
    print!("{:9}", "wins in %");
    for fighter in &fighters {
        print!("{:>8}", fighter.name);
    }
    println!("{:>8}", "all");
    for a in 0..count {
        print!("{:9}", fighters[a].name);
        for b in 0..count {
            if a == b {
                print!("{:>8}", "-");
            } else {
                print!("{:>8.0}", 100.0 * wins[a][b] / played);
            }
        }
        let all: f64 = wins[a].iter().sum();
        println!("{:>8.1}", 100.0 * all / played / (count - 1) as f64);
    }
    summary(&results);
    Ok(())
}

fn summary(results: &[Outcome]) {
    let sum = |value: fn(&Outcome) -> u32| results.iter().map(value).sum::<u32>();
    let (rounds, matches) = (f64::from(sum(|o| o.rounds)), results.len() as f64);
    println!(
        "{matches} matches, round {:.0} s, {:.0}% time-outs, {:.0}% draws, {:.0}% Damnations",
        f64::from(sum(|o| o.seconds)) / rounds,
        100.0 * f64::from(sum(|o| o.time_outs)) / rounds,
        100.0 * f64::from(sum(|o| u32::from(o.winner.is_none()))) / matches,
        100.0 * f64::from(sum(|o| u32::from(o.damned))) / matches,
    );
}

/// Every difficulty against the one below.
pub fn levels(matches: u32) -> Result<(), String> {
    let fighters = crate::fighters()?;
    for pair in Difficulty::ALL.windows(2) {
        let jobs: Vec<u64> = (0..u64::from(matches)).collect();
        let results = run(&jobs, |&seed| {
            let pick = |n: u64| fighters[(n % fighters.len() as u64) as usize].clone();
            let defs = [pick(seed), pick(seed / 8 + seed)];
            fight(defs, [pair[1].skill(), pair[0].skill()], seed)
        });
        let wins = results.iter().filter(|o| o.winner == Some(0)).count();
        print!(
            "{} beats {} in {:.0}%: ",
            pair[1].name(),
            pair[0].name(),
            100.0 * wins as f64 / f64::from(matches)
        );
        summary(&results);
    }
    Ok(())
}

/// How often each move of a fighter is used and what it achieves against everyone.
pub fn moves(id: &str, matches: u32, skill: u32) -> Result<(), String> {
    let fighters = crate::fighters()?;
    let me = fighters
        .iter()
        .find(|def| def.id == id)
        .ok_or(format!("unknown fighter {id}"))?;
    // Uses, hits, blocked, damage.
    let mut table = vec![[0_i32; 4]; me.moves.len()];
    for seed in 0..u64::from(matches) {
        let other = &fighters[(seed % fighters.len() as u64) as usize];
        let mut world = World::new([me.clone(), other.clone()], Rules::default());
        let mut players = [Ai::new(skill, 2 * seed + 1), Ai::new(skill, 2 * seed + 2)];
        let mut last = 0;
        while !matches!(world.state.phase, Phase::MatchOver(_)) {
            let inputs = [0, 1].map(|who| players[who].next(&world, who));
            for event in world.step(inputs) {
                match event {
                    Event::MoveStart { who: 0, index } | Event::Enhanced { who: 0, index } => {
                        table[index][0] += 1;
                        last = index;
                    }
                    Event::Hit {
                        attacker: 0,
                        damage,
                        ..
                    } => {
                        table[last][1] += 1;
                        table[last][3] += damage;
                    }
                    Event::Blocked { attacker: 0, .. } => table[last][2] += 1,
                    _ => {}
                }
            }
        }
    }
    let total: i32 = table.iter().map(|row| row[3]).sum();
    println!(
        "{:16}{:>7}{:>7}{:>9}{:>9}",
        "move", "uses", "hit %", "block %", "damage %"
    );
    for (mv, [uses, hits, blocked, damage]) in me.moves.iter().zip(table) {
        let share = |n: i32, of: i32| 100 * n / of.max(1);
        println!(
            "{:16}{uses:>7}{:>7}{:>9}{:>9}",
            mv.id,
            share(hits, uses),
            share(blocked, uses),
            share(damage, total)
        );
    }
    Ok(())
}
