//! Writes `docs/fighters/*.md` from the fighter files, so that they cannot disagree.

use std::fmt::Write;
use std::path::Path;

use devilish_sim::data::{Dir, Kind, Level, Trigger};
use devilish_sim::{Button, FighterDef, Stance};

fn button(button: Button) -> &'static str {
    match button {
        Button::LP => "Light punch",
        Button::HP => "Heavy punch",
        Button::LK => "Light kick",
        Button::HK => "Heavy kick",
        Button::Block => "Block",
        Button::Throw => "Throw",
    }
}

fn direction(dir: Dir) -> &'static str {
    match dir {
        Dir::Up => "Up",
        Dir::Down => "Down",
        Dir::Forward => "Forward",
        Dir::Back => "Back",
    }
}

fn command(trigger: &Trigger) -> String {
    let steps: Vec<_> = trigger.motion.iter().map(|dir| direction(*dir)).collect();
    let mut parts = Vec::new();
    if !steps.is_empty() {
        parts.push(steps.join(", "));
    }
    parts.extend(trigger.hold.map(|dir| direction(dir).to_string()));
    parts.push(button(trigger.button).to_string());
    parts.join(" + ")
}

fn page(def: &FighterDef) -> String {
    let mut text = format!(
        "# {}\n\n*{}*. Made by `cargo xtask docs` from `assets/fighters/{}.ron`, do not edit.\n\n",
        def.name, def.title, def.id
    );
    let metres = |speed: i32| f64::from(speed) * 60.0 / 1000.0;
    let _ = write!(
        text,
        "| Health | Walks forward | Walks back | Jumps in the air |\n|---|---|---|---|\n\
         | {} | {:.1} m/s | {:.1} m/s | {} |\n",
        def.health,
        metres(def.walk_forward),
        metres(def.walk_back),
        def.air_jumps
    );
    let name = |id: &str| {
        let found = def.moves.iter().find(|mv| mv.id == id);
        found.map_or(id.to_string(), |mv| mv.name.clone())
    };
    for (kind, heading) in [
        (Kind::Normal, "Normal attacks"),
        (Kind::Special, "Specials"),
        (Kind::Super, "Infernal Wrath"),
    ] {
        let _ = write!(
            text,
            "\n## {heading}\n\n| Move | Command | Damage | Height | Starts | Length | On block |\n\
             |---|---|---|---|---|---|---|\n"
        );
        for mv in def.moves.iter().filter(|mv| mv.kind == kind) {
            let mut how = match &mv.trigger {
                Some(trigger) => command(trigger),
                None => {
                    let parent = |other: &&devilish_sim::MoveDef| {
                        other.enhanced.as_deref() == Some(mv.id.as_str())
                    };
                    match def.moves.iter().find(parent) {
                        Some(plain) => format!("{}, then Block", plain.name),
                        None => "answers a caught attack".into(),
                    }
                }
            };
            match mv.stance {
                Stance::Crouch => how = format!("Crouching: {how}"),
                Stance::Air => how = format!("In the air: {how}"),
                _ => {}
            }
            if !mv.follows.is_empty() {
                let before: Vec<_> = mv.follows.iter().map(|id| name(id)).collect();
                let _ = write!(how, ", after {}", before.join(" or "));
            }
            let shot = mv.projectile.as_ref().map(|shot| &shot.hit);
            let hits: Vec<_> = mv.hits.iter().chain(shot).collect();
            let thrown = mv.throw.as_ref().map(|throw| throw.damage);
            let damage: i32 = hits.iter().map(|hit| hit.damage).sum::<i32>() + thrown.unwrap_or(0);
            let mut height: Vec<_> = hits
                .iter()
                .map(|hit| match hit.level {
                    Level::High => "high",
                    Level::Mid => "mid",
                    Level::Low => "low",
                    Level::Overhead => "overhead",
                    Level::Unblockable => "cannot be blocked",
                })
                .collect();
            height.dedup();
            if thrown.is_some() {
                height.push("throw");
            }
            let number = |value: Option<String>| value.unwrap_or_else(|| "-".into());
            let _ = writeln!(
                text,
                "| {} | {how} | {} | {} | {} | {} | {} |",
                mv.name,
                number((damage > 0).then(|| damage.to_string())),
                number((!height.is_empty()).then(|| height.join(", "))),
                number(mv.startup().map(|start| start.to_string())),
                mv.total,
                number(
                    // In the air it depends on the height.
                    mv.advantage_on_block()
                        .filter(|_| mv.stance != Stance::Air)
                        .map(|frames| format!("{frames:+}"))
                ),
            );
        }
    }
    text.push_str("\n## Damnations\n\n| Damnation | Command | Distance |\n|---|---|---|\n");
    for scene in def.finishers() {
        let _ = writeln!(
            text,
            "| {} | {} | {:.1} to {:.1} m |",
            scene.name,
            command(&scene.trigger),
            f64::from(scene.range.0) / 1000.0,
            f64::from(scene.range.1) / 1000.0
        );
    }
    text.push_str(
        "\nTimes are frames, 60 per second. *On block* is who can act first afterwards: positive is \
         good for the attacker. How rules work is in [GAMEPLAY.md](../GAMEPLAY.md).\n",
    );
    text
}

/// Writes all pages, or only compares them.
pub fn run(check: bool) -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/fighters");
    std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
    for def in crate::fighters()? {
        let path = folder.join(format!("{}.md", def.id));
        let text = page(&def);
        if !check {
            std::fs::write(&path, text).map_err(|error| error.to_string())?;
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(&text) {
            return Err(format!("{}.md is old: run `cargo xtask docs`", def.id));
        }
    }
    println!("docs/fighters is up to date");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn pages_match_the_fighters() {
        super::run(true).unwrap();
    }
}
