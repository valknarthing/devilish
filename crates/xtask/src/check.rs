//! Cross-checks between fighters, looks, models, sounds and pictures.

use std::collections::BTreeSet;
use std::path::Path;

use devilish_sim::ROSTER;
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
            // Part of a scene: (frame, clip, from, to).
            if let [
                Value::Number(_),
                Value::String(clip),
                Value::Number(_),
                Value::Number(_),
            ] = &list[..]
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

/// Collects the sounds of scenes, written as (frame, name, volume).
fn sounds(value: &Value, found: &mut BTreeSet<String>) {
    match value {
        Value::Map(map) => map.values().for_each(|value| sounds(value, found)),
        Value::Option(Some(value)) => sounds(value, found),
        Value::Seq(list) => {
            if let [Value::Number(_), Value::String(name), Value::Number(_)] = &list[..] {
                found.insert(name.clone());
            }
            list.iter().for_each(|value| sounds(value, found));
        }
        _ => {}
    }
}

/// Reads a RON file without knowing its type.
fn read(path: &Path) -> Result<Value, String> {
    let fail = |error: String| format!("{}: {error}", path.display());
    let text = std::fs::read_to_string(path).map_err(|error| fail(error.to_string()))?;
    ron::from_str(&text).map_err(|error| fail(error.to_string()))
}

/// Checks all arenas. `common` are the clips that every fighter has.
fn arenas(common: &BTreeSet<String>, problems: &mut Vec<String>) -> Result<(), String> {
    let assets = crate::assets();
    let folder = std::fs::read_dir(assets.join("arenas")).map_err(|error| error.to_string())?;
    let mut files: Vec<_> = folder.flatten().map(|entry| entry.path()).collect();
    files.retain(|path| path.extension().is_some_and(|end| end == "ron"));
    files.sort();
    println!("{} arenas", files.len());
    if files.len() != ROSTER.len() {
        problems.push("every fighter needs an arena".into());
    }
    for path in files {
        let id = path.file_stem().unwrap_or_default().to_string_lossy();
        let arena = read(&path)?;
        let mut wanted = BTreeSet::new();
        clips(&arena, None, &mut wanted);
        if wanted.is_empty() {
            problems.push(format!("{id}: no stage kill"));
        }
        for clip in wanted.difference(common) {
            problems.push(format!("{id}: not every fighter has the clip {clip}"));
        }
        check_sounds(&id, &arena, problems);
        let (nodes, _) = contents(&path.with_extension("glb"))?;
        if !nodes.contains("ground") {
            problems.push(format!("{id}: the scene has no ground"));
        }
        let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
        for prop in text.split('"').filter(|name| name.starts_with("swing_")) {
            if !nodes.contains(prop) {
                problems.push(format!("{id}: the scene has no {prop}"));
            }
        }
        if !assets.join(format!("ui/arenas/{id}.png")).exists() {
            problems.push(format!("{id}: no preview"));
        }
    }
    Ok(())
}

fn check_sounds(id: &str, value: &Value, problems: &mut Vec<String>) {
    let mut names = BTreeSet::new();
    sounds(value, &mut names);
    let file = |name: &str| crate::assets().join(format!("audio/{name}.ogg")).exists();
    for name in names {
        if !file(&name) && !file(&format!("{name}_0")) {
            problems.push(format!("{id}: no sound {name}"));
        }
    }
}

/// The general tracks must be there; the own tracks of title and arenas may follow later.
fn music(problems: &mut Vec<String>) {
    let audio = crate::assets().join("audio");
    for name in ["music_fight", "music_judgment"] {
        if !audio.join(format!("{name}.ogg")).exists() {
            problems.push(format!("no music {name}"));
        }
    }
    let mut own = 0;
    let arenas = std::fs::read_dir(crate::assets().join("arenas"))
        .into_iter()
        .flatten();
    for entry in arenas.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "ron") {
            let id = path.file_stem().unwrap_or_default().to_string_lossy();
            own += usize::from(audio.join(format!("music_{id}.ogg")).exists());
        }
    }
    println!("{own} arenas with their own music");
}

/// Reports everything that is missing.
pub fn run() -> Result<(), String> {
    let assets = crate::assets();
    let mut problems = Vec::new();
    let mut common: Option<BTreeSet<String>> = None;
    for def in crate::fighters()? {
        let id = &def.id;
        // Struct fields become string keys.
        let look = read(&assets.join(format!("looks/{id}.ron")))?;
        check_sounds(id, &look, &mut problems);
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
        if def.damnations.len() != 2 {
            problems.push(format!("{id}: needs two Damnations"));
        }
        common = Some(match common {
            Some(common) => common.intersection(&has).cloned().collect(),
            None => has,
        });
    }
    arenas(&common.unwrap_or_default(), &mut problems)?;
    music(&mut problems);
    for layer in ["thorns", "word", "glow"] {
        if !assets.join(format!("ui/logo_{layer}.png")).exists() {
            problems.push(format!(
                "no layer {layer} of the logo, run tools/build_logo.sh"
            ));
        }
    }
    if !assets.join("audio/music_title.beat").exists() {
        problems.push("no beat for the logo, run tools/audio/music.py".into());
    }
    if problems.is_empty() {
        println!("all assets fit together");
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}
