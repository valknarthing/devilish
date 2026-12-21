//! Every combo of `assets/trials.ron` works as it is written there.

use std::path::Path;
use std::sync::Arc;

use devilish_sim::trials::{JUMP, Trials, ring};
use devilish_sim::{Attempt, FighterDef, InputFrame, Performer, ROSTER, Rules, Trial};

fn assets(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::read_to_string(path.join(name)).unwrap()
}

fn fighters() -> Vec<Arc<FighterDef>> {
    let read = |id: &&str| FighterDef::from_ron(&assets(&format!("fighters/{id}.ron"))).unwrap();
    ROSTER.iter().map(|id| Arc::new(read(id))).collect()
}

fn trials() -> Trials {
    ron::from_str(&assets("trials.ron")).unwrap()
}

/// Performs a trial `late` frames later per step. Returns the finished steps.
fn perform(def: &Arc<FighterDef>, victim: &Arc<FighterDef>, trial: &Trial, late: u16) -> usize {
    let mut trial = trial.clone();
    for (wait, id) in trial.steps.iter_mut().skip(1) {
        // The way down of a jump leaves no choice.
        *wait += if id.starts_with('j') { 0 } else { late };
    }
    let mut world = ring([def.clone(), victim.clone()], Rules::default(), trial.gap);
    let (mut performer, mut attempt) = (Performer::default(), Attempt::default());
    for _ in 0..600 {
        let input = performer.next(&world, &trial).unwrap_or(InputFrame::NONE);
        let events = world.step([input, InputFrame::NONE]);
        if attempt.observe(def, &trial, &events) {
            return attempt.done;
        }
    }
    attempt.done
}

#[test]
fn every_combo_works_against_everybody() {
    let (fighters, trials) = (fighters(), trials());
    assert_eq!(trials.len(), ROSTER.len());
    let mut broken = Vec::new();
    for def in &fighters {
        assert_eq!(trials[&def.id].len(), 6, "{}", def.id);
        for (number, trial) in trials[&def.id].iter().enumerate() {
            for victim in &fighters {
                let done = perform(def, victim, trial, 0);
                if done < trial.steps.len() {
                    let number = number + 1;
                    broken.push(format!("{} {number} against {}: {done}", def.id, victim.id));
                }
            }
        }
    }
    assert!(broken.is_empty(), "{broken:#?}");
}

#[test]
fn no_combo_needs_perfect_timing() {
    let (fighters, trials) = (fighters(), trials());
    let mut hard = Vec::new();
    for def in &fighters {
        for (number, trial) in trials[&def.id].iter().enumerate() {
            let last = trial.steps.len();
            if perform(def, &fighters[0], trial, 1) < last {
                hard.push(format!("{} {}", def.id, number + 1));
            }
        }
    }
    assert!(hard.is_empty(), "{hard:#?}");
}

#[test]
fn another_combo_does_not_count() {
    let (fighters, trials) = (fighters(), trials());
    let def = &fighters[0];
    let [cancel, string] = [&trials["lucifer"][0], &trials["lucifer"][1]];
    let mut world = ring([def.clone(), def.clone()], Rules::default(), string.gap);
    let (mut performer, mut attempt) = (Performer::default(), Attempt::default());
    for _ in 0..200 {
        let input = performer.next(&world, string).unwrap_or(InputFrame::NONE);
        let events = world.step([input, InputFrame::NONE]);
        assert!(!attempt.observe(def, cancel, &events));
    }
    assert_eq!(attempt.done, 0);
    // A pause lets the opponent recover, and the count starts again.
    let mut slow = string.clone();
    slow.steps[1].0 = 60;
    assert!(perform(def, def, &slow, 0) <= 1);
    assert_ne!(string.steps[0].1, JUMP);
}
