//! Cross-checks between fighters, looks, models, sounds and pictures.

use std::collections::BTreeSet;
use std::path::Path;

use ron::Value;

/// Names of nodes and clips of a binary glTF file.
fn contents(path: &Path) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
    let fail = |text: &str| format!("{}: {text}", path.display());
    let data = std::fs::read(path).map_err(|error| fail(&error.to_string()))?;
    let length = data
        .get(12..16)
        .filter(|_| data.starts_with(b"glTF"))
        .ok_or_else(|| fail("not a binary glTF file (is Git LFS installed?)"))?;
    let length = u32::from_le_bytes([length[0], length[1], length[2], length[3]]) as usize;
    let json = data.get(20..20 + length).ok_or_else(|| fail("cut off"))?;
    let json: serde_json::Value =
        serde_json::from_slice(json).map_err(|error| fail(&error.to_string()))?;
    let names = |list: &str| {
        let entries = json[list].as_array().into_iter().flatten();
        entries
            .filter_map(|entry| entry["name"].as_str().map(String::from))
            .collect()
    };
    Ok((names("nodes"), names("animations")))
}

/// Collects every clip a look mentions.
fn clips(value: &Value, key: Option<&str>, found: &mut BTreeSet<String>) {
    match value {
        Value::Map(map) => {
            for (name, value) in map.iter() {
                let name = match name {
                    Value::String(name) => Some(name.as_str()),
                    _ => None,
                };
                clips(value, name, found);
            }
        }
        Value::Seq(list) => {
            // Written as (clip, from, to).
            if let (Some("intro" | "victory" | "idle" | "guard"), Some(Value::String(clip))) =
                (key, list.first())
            {
                found.insert(clip.clone());
            }
            for value in list {
                clips(value, None, found);
            }
        }
        Value::String(clip) if key == Some("clip") => {
            found.insert(clip.clone());
        }
        Value::Option(Some(value)) => clips(value, key, found),
        _ => {}
    }
}

/// Reports everything that is missing.
pub fn run() -> Result<(), String> {
    let assets = crate::assets();
    let mut problems = Vec::new();
    for def in crate::fighters()? {
        let id = &def.id;
        let path = assets.join(format!("looks/{id}.ron"));
        let text = std::fs::read_to_string(&path).map_err(|error| format!("{id}: {error}"))?;
        // Struct fields become string keys.
        let look: Value = ron::from_str(&text).map_err(|error| format!("{id}: {error}"))?;
        let (nodes, has) = match contents(&assets.join(format!("models/{id}.glb"))) {
            Ok(found) => found,
            Err(problem) => {
                problems.push(problem);
                continue;
            }
        };
        let mut wanted = BTreeSet::new();
        clips(&look, None, &mut wanted);
        println!(
            "{id}: {} moves, {} of {} clips used",
            def.moves.len(),
            wanted.len(),
            has.len()
        );
        if wanted.len() < 8 {
            problems.push(format!(
                "{id}: hardly any clips found, is the look readable?"
            ));
        }
        for clip in wanted.difference(&has) {
            problems.push(format!("{id}: the model has no clip {clip}"));
        }
        for node in [
            "Hips",
            "Head",
            "neck",
            "RightHand",
            "Head_on",
            "Head_loose",
            "Stump",
        ] {
            if !nodes.contains(node) {
                problems.push(format!("{id}: the model has no part {node}"));
            }
        }
        if !assets.join(format!("ui/portraits/{id}.png")).exists() {
            problems.push(format!("{id}: no portrait"));
        }
        if def.damnations.is_empty() {
            println!("  note: no Damnation yet");
        }
    }
    if problems.is_empty() {
        println!("all assets fit together");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
