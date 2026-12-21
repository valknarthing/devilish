//! The rules of the fight, one by one.

mod common;

use common::{duel, load, match_of, play};
use devilish_sim::input::InputFrame as I;
use devilish_sim::{Action, Event, Phase};

const LP: u16 = I::LP;
const HP: u16 = I::HP;
const HK: u16 = I::HK;
const LK: u16 = I::LK;
const BLOCK: u16 = I::BLOCK;
const THROW: u16 = I::THROW;
const D: u16 = I::DOWN;
const R: u16 = I::RIGHT;
const L: u16 = I::LEFT;

fn hits(events: &[Event]) -> Vec<i32> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Hit { damage, .. } => Some(*damage),
            _ => None,
        })
        .collect()
}

fn blocked(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| matches!(e, Event::Blocked { .. }))
        .count()
}

#[test]
fn every_fighter_file_is_valid() {
    let dir = format!("{}/../../assets/fighters", env!("CARGO_MANIFEST_DIR"));
    for entry in std::fs::read_dir(dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let id = name
            .strip_suffix(".ron")
            .expect("only .ron files belong here");
        assert_eq!(load(id).id, id, "file name and ID must match");
    }
}

/// Damage of one of Lucifer's moves, so that balancing does not break these tests.
fn damage(id: &str) -> i32 {
    let def = common::load("lucifer");
    let mv = &def.moves[def.find(id).unwrap()];
    let hit = mv.hits.first().or(mv.projectile.as_ref().map(|p| &p.hit));
    hit.map_or_else(|| mv.throw.unwrap().damage, |hit| hit.damage)
}

#[test]
fn nobody_acts_before_the_signal() {
    let mut world = match_of("lucifer", "reaper");
    let x = world.state.fighters[0].x;
    play(&mut world, &[(60, R | LP)], L | HP);
    assert_eq!(world.state.phase, Phase::Intro);
    assert_eq!(world.state.fighters[0].x, x);
}

#[test]
fn jab_hits_in_range_and_whiffs_outside() {
    let mut near = duel("lucifer", "reaper", 900);
    assert_eq!(
        hits(&play(&mut near, &[(1, LP), (20, 0)], 0)),
        [damage("lp")]
    );
    let mut far = duel("lucifer", "reaper", 3000);
    assert!(hits(&play(&mut far, &[(1, LP), (20, 0)], 0)).is_empty());
}

#[test]
fn high_attacks_miss_crouching_fighters() {
    let mut world = duel("lucifer", "reaper", 900);
    assert!(hits(&play(&mut world, &[(3, 0), (1, LP), (20, 0)], D)).is_empty());
}

#[test]
fn block_levels() {
    // (attack, defender input, blocked?)
    let cases = [
        (HP, BLOCK, true),
        (HP, BLOCK | D, true),
        (D | LK, BLOCK, false),
        (D | LK, BLOCK | D, true),
        (R | HP, BLOCK, true),
        (R | HP, BLOCK | D, false),
    ];
    for (attack, defence, expect) in cases {
        let mut world = duel("lucifer", "reaper", 900);
        let events = play(&mut world, &[(4, 0), (1, attack), (45, 0)], defence);
        assert_eq!(
            blocked(&events) > 0,
            expect,
            "{attack:b} against {defence:b}"
        );
        assert_eq!(
            hits(&events).is_empty(),
            expect,
            "{attack:b} against {defence:b}"
        );
    }
}

#[test]
fn blocked_normals_are_free_and_specials_chip_without_killing() {
    let mut world = duel("lucifer", "reaper", 900);
    play(&mut world, &[(4, 0), (1, HP), (40, 0)], BLOCK);
    assert_eq!(world.state.fighters[1].health, world.defs[1].health);
    world.state.fighters[1].health = 3;
    play(&mut world, &[(2, D), (2, R), (1, R | LP), (80, 0)], BLOCK);
    assert_eq!(world.state.fighters[1].health, 1);
}

#[test]
fn string_is_a_true_combo_with_scaling() {
    let mut world = duel("lucifer", "reaper", 900);
    let script = [(1, LP), (9, 0), (1, LP), (10, 0), (1, HP), (30, 0)];
    let events = play(&mut world, &script, 0);
    let expected = [damage("lp"), damage("lp2"), damage("lp3") * 90 / 100];
    assert_eq!(hits(&events), expected, "third hit does 90%");
    assert!(matches!(
        world.state.fighters[1].action,
        Action::Launched | Action::Down
    ));
}

#[test]
fn fireball_flies_and_hits() {
    let mut world = duel("lucifer", "reaper", 4000);
    let events = play(&mut world, &[(2, D), (2, R), (1, R | LP), (70, 0)], 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ProjectileSpawn { owner: 0, .. }))
    );
    assert_eq!(hits(&events), [damage("morningstar")]);
    assert!(world.state.projectiles.is_empty());
}

#[test]
fn enhanced_special_costs_one_segment() {
    let mut world = duel("lucifer", "reaper", 4000);
    world.state.fighters[0].meter = 150;
    let script = [(2, D), (2, R), (1, R | LP), (3, 0), (1, BLOCK), (60, 0)];
    let events = play(&mut world, &script, 0);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Enhanced { who: 0, .. }))
    );
    assert_eq!(hits(&events), [damage("morningstar_ex")]);
    assert!(world.state.fighters[0].meter < 100);
}

#[test]
fn throw_beats_block_and_can_be_broken() {
    let mut world = duel("lucifer", "reaper", 800);
    let events = play(&mut world, &[(4, 0), (1, THROW), (60, 0)], BLOCK);
    assert_eq!(hits(&events), [damage("throw")]);

    let mut world = duel("lucifer", "reaper", 800);
    play(&mut world, &[(1, THROW), (7, 0)], 0);
    assert_eq!(world.state.fighters[1].action, Action::Held);
    let events = play(&mut world, &[(1, 0)], THROW);
    assert!(events.contains(&Event::ThrowTech));
    assert_eq!(world.state.fighters[1].health, world.defs[1].health);
}

#[test]
fn breaker_escapes_a_combo() {
    let mut world = duel("lucifer", "reaper", 900);
    world.state.fighters[1].meter = 200;
    play(&mut world, &[(1, LP), (8, 0)], 0);
    assert!(world.state.fighters[1].stunned());
    // The press happens during the impact freeze and takes effect right after it.
    let events = play(&mut world, &[(6, 0)], L | BLOCK);
    assert!(events.contains(&Event::Breaker { who: 1 }));
    assert!(world.state.fighters[1].meter < 100);
}

#[test]
fn armor_absorbs_exactly_one_hit() {
    // The reaper jabs into Wing Guard and gets hit for it.
    let mut world = duel("lucifer", "reaper", 900);
    play(&mut world, &[(2, D), (2, L), (1, L | HP)], 0);
    let mut events = play(&mut world, &[(1, 0)], LP);
    events.extend(play(&mut world, &[(40, 0)], 0));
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

#[test]
fn dash_moves_further_than_walking() {
    let mut walk = duel("lucifer", "reaper", 4000);
    play(&mut walk, &[(20, R)], 0);
    let mut dash = duel("lucifer", "reaper", 4000);
    play(&mut dash, &[(2, R), (2, 0), (16, R)], 0);
    assert!(dash.state.fighters[0].x > walk.state.fighters[0].x + 500);
}

#[test]
fn jump_crosses_over_and_turns_around() {
    let mut world = duel("lucifer", "reaper", 1200);
    play(&mut world, &[(2, R | I::UP), (60, 0)], 0);
    let [a, b] = &world.state.fighters;
    assert!(a.x > b.x, "{} {}", a.x, b.x);
    assert_eq!((a.facing, b.facing), (-1, 1));
}

#[test]
fn full_match_reaches_judgment_and_ends() {
    let mut world = duel("lucifer", "reaper", 900);
    world.state.fighters[1].health = 10;
    play(&mut world, &[(1, HP), (40, 0)], 0);
    assert_eq!(world.state.phase, Phase::RoundOver(Some(0)));
    play(&mut world, &[(280, 0)], 0);
    assert_eq!((world.state.phase, world.state.round), (Phase::Fight, 2));
    world.state.fighters[0].x = -450;
    world.state.fighters[1].x = 450;
    world.state.fighters[1].health = 10;
    play(&mut world, &[(1, HP), (40, 0)], 0);
    assert_eq!(world.state.phase, Phase::Judgment(0));
    play(&mut world, &[(150, 0)], LP | L);
    assert_eq!(
        world.state.fighters[1].action,
        Action::Dazed,
        "the loser cannot act"
    );
    world.state.fighters[0].x = world.state.fighters[1].x - 900;
    let events = play(&mut world, &[(1, HP), (120, 0)], 0);
    assert!(events.contains(&Event::MatchEnd { winner: Some(0) }));
    assert_eq!(world.state.fighters[1].action, Action::Dead);
}

#[test]
fn spared_loser_collapses_after_eight_seconds() {
    let mut world = duel("lucifer", "reaper", 900);
    world.state.wins = [1, 0];
    world.state.fighters[1].health = 10;
    play(&mut world, &[(1, HP), (600, 0)], 0);
    assert_eq!(world.state.phase, Phase::MatchOver(Some(0)));
}

#[test]
fn time_out_goes_to_the_healthier_fighter() {
    let mut world = duel("lucifer", "reaper", 3000);
    world.state.fighters[0].health = 900;
    world.state.clock = 2;
    let events = play(&mut world, &[(3, 0)], 0);
    assert!(events.contains(&Event::RoundEnd {
        winner: Some(1),
        perfect: true,
        time_out: true
    }));
}

#[test]
fn time_out_compares_life_bars_not_points() {
    // Player one has more points left, player two the fuller bar.
    let mut world = duel("devil", "harpy", 3000);
    let full = [0, 1].map(|who| world.defs[who].health);
    assert!(full[0] > full[1]);
    world.state.fighters[0].health = full[1] - 10;
    world.state.fighters[1].health = full[1] - 20;
    world.state.clock = 1;
    let events = play(&mut world, &[(1, 0)], 0);
    let won = |e: &Event| {
        matches!(
            e,
            Event::RoundEnd {
                winner: Some(1),
                ..
            }
        )
    };
    assert!(events.iter().any(won), "{events:?}");
}

#[test]
fn attacks_of_the_loser_end_with_the_time() {
    for wins in [[0, 0], [1, 0]] {
        for (button, gap, clock) in [(HP, 900, 6), (THROW, 700, 14)] {
            let mut world = duel("lucifer", "reaper", gap);
            world.state.wins = wins;
            world.state.fighters[1].health = 100;
            world.state.clock = clock;
            play(&mut world, &[(1, 0)], button);
            let events = play(&mut world, &[(80, 0)], 0);
            assert!(events.iter().any(|e| matches!(e, Event::RoundEnd { .. })));
            assert_eq!(hits(&events), [], "wins {wins:?}, button {button}");
        }
    }
}

#[test]
fn a_round_is_untouched_only_without_any_loss() {
    for hurt in [false, true] {
        let mut world = duel("lucifer", "reaper", 900);
        if hurt {
            play(&mut world, &[(40, 0)], LP);
            assert!(world.state.fighters[0].health < world.defs[0].health);
            // Healed since.
            world.state.fighters[0].health = world.defs[0].health;
        }
        world.state.fighters[1].health = 0;
        let events = play(&mut world, &[(1, 0)], 0);
        let end = events.iter().find_map(|e| match e {
            Event::RoundEnd { perfect, .. } => Some(*perfect),
            _ => None,
        });
        assert_eq!(end, Some(!hurt));
    }
}

#[test]
fn the_falling_loser_always_gets_up_for_judgment() {
    let mut world = duel("lucifer", "reaper", 900);
    world.state.wins = [1, 0];
    world.state.fighters[1].health = 10;
    play(&mut world, &[(1, HP), (12, 0)], 0);
    assert_eq!(world.state.phase, Phase::Judgment(0));
    // Keeps hitting without a pause while the loser falls and gets up.
    let mut swaying = 0;
    for step in 0..400 {
        world.state.fighters[0].x = world.state.fighters[1].x - 700;
        world.step([I(if step % 8 == 0 { LP } else { 0 }), I::NONE]);
        if world.state.phase != Phase::Judgment(0) {
            break;
        }
        swaying += u32::from(world.state.fighters[1].action == Action::Dazed);
    }
    assert!(swaying >= 30, "time to enter a Damnation, not {swaying}");
    assert_eq!(
        world.state.phase,
        Phase::MatchOver(Some(0)),
        "then any hit ends it"
    );
}

#[test]
fn specials_pressed_during_the_impact_come_out() {
    for wait in 0..12 {
        let mut world = duel("lucifer", "reaper", 900);
        play(&mut world, &[(1, HP)], 0);
        while !world.state.fighters[0].contact {
            world.step([I::NONE; 2]);
        }
        // As long as the freeze of a caught attack, or the command alone would outlast it.
        world.state.hit_stop = 16;
        let first = world.state.fighters[0].action;
        let events = play(
            &mut world,
            &[(wait, 0), (2, D), (1, 0), (2, R), (1, R | LP), (20, 0)],
            0,
        );
        let started = events.iter().any(
            |e| matches!(e, Event::MoveStart { who: 0, index } if Action::Attack(*index) != first),
        );
        assert!(started, "pressed after {wait} steps");
    }
}

#[test]
fn simultaneous_knockout_is_a_draw() {
    let mut world = duel("lucifer", "lucifer", 900);
    for fighter in &mut world.state.fighters {
        fighter.health = 5;
    }
    let events = play(&mut world, &[(1, HP), (20, 0)], HP);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::RoundEnd { winner: None, .. })),
        "{events:?}"
    );
}

#[test]
fn heavy_kick_whiff_is_punishable() {
    let def = load("lucifer");
    let kick = &def.moves[def.find("hk").unwrap()];
    assert!(kick.advantage_on_block().unwrap() < 0);
    let _ = HK;
}
