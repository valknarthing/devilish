//! Looks for combos that work: every step is tried in the real rules with every timing.

use std::sync::Arc;

use devilish_sim::data::Kind;
use devilish_sim::trials::{JUMP, ring, step_inputs};
use devilish_sim::{Event, FighterDef, InputFrame as I, Rules, Stance, World};

/// Longest pause before a step.
const WAIT: u16 = 95;
/// Combos kept after each step.
const BEAM: usize = 160;

#[derive(Clone)]
struct Node {
    world: World,
    steps: Vec<(u16, String)>,
    /// Steps that hit.
    hits: u16,
    /// Smallest number of frames in which a step works.
    ease: u16,
    damage: i32,
}

/// Performs `id` after the current moment. Returns the world after the last input and the damage of
/// the whole combo, if the move hits and continues it.
fn attempt(mut world: World, id: &str, hits: u16) -> Option<(World, i32)> {
    let def = world.defs[0].clone();
    let index = def.find(id);
    let right = world.state.fighters[0].facing > 0;
    // A move with several strikes must not count twice.
    let (mut begun, mut landed) = (false, false);
    let mut look = |world: &mut World, input: I| -> Option<()> {
        for event in world.step([input, I::NONE]) {
            if let Event::MoveStart { who: 0, index: by } | Event::Enhanced { who: 0, index: by } =
                event
            {
                begun |= Some(by) == index;
            }
            if let Event::Hit {
                attacker: 0,
                index: by,
                combo,
                ..
            } = event
            {
                if combo == 1 && hits > 0 {
                    return None;
                }
                landed |= begun && Some(by) == index && combo > hits;
            }
        }
        Some(())
    };
    for input in step_inputs(&def, id)? {
        look(&mut world, if right { input } else { input.mirrored() })?;
    }
    let after = world.clone();
    if id == JUMP {
        return Some((after, 0));
    }
    let mut damage = 0;
    for _ in 0..130 {
        look(&mut world, I::NONE)?;
        damage = damage.max(world.state.fighters[1].combo_damage);
    }
    landed.then_some((after, damage))
}

fn grow(node: &Node, id: &str) -> Vec<Node> {
    let mut world = node.world.clone();
    let mut run: Vec<(u16, World, i32)> = Vec::new();
    for wait in 0..=WAIT {
        match attempt(world.clone(), id, node.hits) {
            Some((after, damage)) => run.push((wait, after, damage)),
            None if !run.is_empty() => break,
            None => {}
        }
        world.step([I::NONE; 2]);
    }
    let count = run.len();
    // Early, and in the air also late: a deep hit leaves time for more after landing.
    let mut picks = vec![(count / 2).min(4)];
    if node.steps.last().is_some_and(|(_, id)| id == JUMP) {
        picks.extend([count * 2 / 3, count.saturating_sub(3)]);
    }
    let picked = picks.into_iter().filter_map(|pick| run.get(pick));
    picked
        .map(|(wait, world, damage)| {
            let mut steps = node.steps.clone();
            steps.push((*wait, id.into()));
            Node {
                world: world.clone(),
                steps,
                hits: node.hits + 1,
                ease: node.ease.min(count as u16),
                damage: *damage,
            }
        })
        .collect()
}

fn search(def: &Arc<FighterDef>, gap: i32, jump: bool) -> Vec<Node> {
    let start = Node {
        world: ring(
            [def.clone(), def.clone()],
            Rules {
                round_seconds: 0,
                ..Rules::default()
            },
            gap,
        ),
        steps: Vec::new(),
        hits: 0,
        ease: WAIT,
        damage: 0,
    };
    let mut level = vec![start];
    if jump {
        let (world, _) = attempt(level[0].world.clone(), JUMP, 0).unwrap();
        level[0].world = world;
        level[0].steps.push((0, JUMP.into()));
    }
    let mut found = Vec::new();
    for _ in 0..6 {
        let mut next: Vec<Node> = Vec::new();
        for node in &level {
            let last = node.steps.last().map_or("", |(_, id)| id.as_str());
            for mv in &def.moves {
                let enhanced = def
                    .moves
                    .iter()
                    .any(|m| m.enhanced.as_deref() == Some(&*mv.id));
                let known = mv.trigger.is_some() || enhanced;
                let air = mv.stance == Stance::Air;
                if !known || mv.throw.is_some() || mv.counter.is_some() || air != (last == JUMP) {
                    continue;
                }
                if !mv.follows.is_empty() && !mv.follows.iter().any(|id| id == last) {
                    continue;
                }
                next.extend(grow(node, &mv.id).into_iter().filter(|node| node.ease >= 4));
            }
        }
        next.sort_by_key(|node| -node.damage);
        next.truncate(BEAM);
        found.extend(next.iter().cloned());
        level = next;
    }
    found
}

/// What makes a combo easy or hard.
struct Found {
    gap: i32,
    node: Node,
    cost: i32,
    jump: bool,
    special: bool,
    wrath: bool,
}

/// Chooses six combos from easy to hard and prints them for `assets/trials.ron`.
pub fn run(def: &Arc<FighterDef>) -> Result<(), String> {
    let searches = [
        (1000, false),
        (1300, true),
        (1500, true),
        (1700, true),
        (1900, true),
        (2100, true),
    ];
    let found: Vec<Found> = std::thread::scope(|scope| {
        let tasks =
            searches.map(|(gap, jump)| (gap, jump, scope.spawn(move || search(def, gap, jump))));
        tasks
            .into_iter()
            .flat_map(|(gap, jump, task)| {
                task.join().unwrap().into_iter().map(move |node| {
                    let moves: Vec<_> = node
                        .steps
                        .iter()
                        .filter_map(|(_, id)| def.find(id))
                        .collect();
                    let any = |kind: Kind| moves.iter().any(|i| def.moves[*i].kind == kind);
                    Found {
                        gap,
                        cost: moves.iter().map(|i| def.moves[*i].cost).sum(),
                        jump,
                        special: any(Kind::Special),
                        wrath: any(Kind::Super),
                        node,
                    }
                })
            })
            .filter(|found| found.node.hits > 1 && found.cost <= 300)
            .collect()
    });
    if std::env::var_os("ALL").is_some() {
        for f in &found {
            println!(
                "{} {} {} {:?}",
                f.gap, f.node.ease, f.node.damage, f.node.steps
            );
        }
    }
    let tiers: [(&str, &dyn Fn(&Found) -> bool); 7] = [
        ("cancel", &|f| {
            f.node.hits == 2 && f.special && f.cost == 0 && !f.jump && f.node.ease >= 6
        }),
        ("string", &|f| {
            !f.special && f.cost == 0 && !f.jump && f.node.hits >= 3
        }),
        ("ground", &|f| {
            f.special && f.cost == 0 && !f.jump && f.node.hits >= 3
        }),
        ("jump", &|f| f.jump && f.cost == 0 && f.node.hits >= 2),
        ("enhanced", &|f| f.cost > 0 && !f.wrath && f.node.hits >= 3),
        ("enhanced, jump", &|f| {
            f.cost > 0 && !f.wrath && f.jump && f.node.hits >= 4
        }),
        ("wrath", &|f| f.wrath && f.node.hits >= 3),
    ];
    let mut chosen: Vec<&Found> = Vec::new();
    println!("    \"{}\": [", def.id);
    for (name, fits) in tiers {
        let mut all: Vec<_> = found.iter().filter(|f| fits(f)).collect();
        all.sort_by_key(|f| (-f.node.damage, -i32::from(f.node.ease)));
        let ids = |f: &Found| {
            f.node
                .steps
                .iter()
                .map(|(_, id)| id.clone())
                .collect::<Vec<_>>()
        };
        let new = all
            .into_iter()
            .find(|f| chosen.iter().all(|old| ids(old) != ids(f)));
        let Some(f) = new else {
            println!("        // none: {name}");
            continue;
        };
        chosen.push(f);
        let steps: Vec<_> = f
            .node
            .steps
            .iter()
            .map(|(wait, id)| format!("({wait}, \"{id}\")"))
            .collect();
        println!(
            "        // {name}: {} damage, {} frames",
            f.node.damage, f.node.ease
        );
        println!("        (gap: {}, steps: [{}]),", f.gap, steps.join(", "));
    }
    println!("    ],");
    Ok(())
}
