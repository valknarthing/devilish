//! Developer tasks: `cargo xtask balance` and `cargo xtask check-assets`.

mod balance;
mod check;
mod docs;
mod trials;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use devilish_sim::{FighterDef, ROSTER};

const HELP: &str = "\
Usage: cargo xtask <task>

  balance [MATCHES] [SKILL]  computer against computer, every pairing (default: 60 matches, skill 70)
  levels [MATCHES]           each difficulty against the next one
  moves ID [MATCHES] [SKILL] how often each move is used, and what it achieves
  trials ID                  look for combos that work, for assets/trials.ron
  check-assets               fighters, looks, models, sounds and pictures fit together
  docs                       write docs/fighters from the fighter files";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |index: usize, default: u32| {
        args.get(index)
            .map_or(Ok(default), |text| text.parse::<u32>())
            .map_err(|error| error.to_string())
    };
    let result = match args.first().map(String::as_str) {
        Some("balance") => number(1, 60)
            .and_then(|matches| Ok((matches, number(2, 70)?)))
            .and_then(|(matches, skill)| balance::pairings(matches, skill)),
        Some("levels") => number(1, 200).and_then(balance::levels),
        Some("moves") => {
            let id = args.get(1).map_or("lucifer", String::as_str);
            number(2, 400).and_then(|matches| balance::moves(id, matches, number(3, 70)?))
        }
        Some("trials") => fighters().and_then(|all| {
            let wanted = args.get(1).map_or("lucifer", String::as_str);
            let found = all.iter().find(|def| def.id == wanted);
            trials::run(found.ok_or(format!("no fighter {wanted}"))?)
        }),
        Some("check-assets") => check::run(),
        Some("docs") => docs::run(false),
        _ => Err(HELP.into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

fn fighters() -> Result<Vec<Arc<FighterDef>>, String> {
    ROSTER
        .iter()
        .map(|id| {
            let path = assets().join(format!("fighters/{id}.ron"));
            let text = std::fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let def = FighterDef::from_ron(&text).map_err(|error| error.to_string())?;
            Ok(Arc::new(def))
        })
        .collect()
}
