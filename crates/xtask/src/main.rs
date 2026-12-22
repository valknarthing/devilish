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
  docs                       write docs/fighters from the fighter files
  media [PART...]            screenshots, videos and tapes for marketing, see docs/MEDIA.md:
                             shoot, stills, cut, tapes, site (default: all five)";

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
        Some("media") => media(&args[1..]),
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

/// Runs the scripts in `tools/media` and the tapes in `docs/tapes`, from the root of the project.
fn media(parts: &[String]) -> Result<(), String> {
    let all = ["shoot", "stills", "cut", "tapes", "site"].map(String::from);
    let parts = if parts.is_empty() { &all[..] } else { parts };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let run = |program: &str, args: &[&str]| -> Result<(), String> {
        let status = std::process::Command::new(program)
            .args(args)
            .current_dir(&root)
            .status()
            .map_err(|error| format!("{program}: {error}"))?;
        status
            .success()
            .then_some(())
            .ok_or(format!("{program} {} failed", args.join(" ")))
    };
    for part in parts {
        match part.as_str() {
            "shoot" => run("python3", &["-I", "tools/media/shoot.py"])?,
            "stills" => run("python3", &["-I", "tools/media/stills.py"])?,
            "cut" => run("python3", &["-I", "tools/media/cut.py"])?,
            "site" => run("python3", &["-I", "tools/media/site.py"])?,
            "tapes" => {
                run("vhs", &["docs/tapes/install.tape"])?;
                run("vhs", &["docs/tapes/dev_tour.tape"])?;
            }
            other => return Err(format!("unknown part {other}\n\n{HELP}")),
        }
    }
    Ok(())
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
