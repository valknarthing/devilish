//! The language on the screen.
//!
//! The game is written in English. `assets/words/de.ron` holds the German words, with the English
//! ones as keys, so a missing line is shown in English instead of not at all. Numbers and names
//! come in as `{}`.

use std::collections::HashMap;
use std::path::Path;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Languages to choose from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs)]
pub enum Language {
    #[default]
    English,
    German,
}

impl Language {
    /// What the user's system speaks. English unless it is German.
    pub fn of_system() -> Self {
        let german = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .is_some_and(|value| value.starts_with("de"));
        if german { Self::German } else { Self::English }
    }

    /// Its own name for itself.
    pub fn name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
        }
    }
}

/// All words of the game.
#[derive(Resource, Default)]
pub struct Words {
    /// Language in use.
    pub language: Language,
    german: HashMap<String, String>,
}

impl Words {
    /// Reads the translations.
    pub fn load(assets: &Path) -> Result<Self, String> {
        let path = assets.join("words/de.ron");
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        let german = ron::from_str(&text).map_err(|error| format!("words/de.ron: {error}"))?;
        Ok(Self {
            language: Language::default(),
            german,
        })
    }

    /// The text in the current language.
    pub fn say(&self, text: &str) -> String {
        if self.language == Language::English {
            return text.into();
        }
        self.find(text).unwrap_or_else(|| text.into())
    }

    fn find(&self, text: &str) -> Option<String> {
        if let Some(word) = self.german.get(text) {
            return Some(word.clone());
        }
        // "Reap, enhanced", "Infernal Wrath: Midnight" and "Arcade: Mercy" are put together.
        [", ", ": "].into_iter().find_map(|joint| {
            let (first, second) = text.split_once(joint)?;
            let (first, second) = (self.german.get(first)?, self.german.get(second)?);
            Some(format!("{first}{joint}{second}"))
        })
    }

    /// The same for a text with gaps: every `{}` takes the next part.
    pub fn fill(&self, text: &str, parts: &[&str]) -> String {
        let said = self.say(text);
        let mut pieces = said.split("{}");
        let mut line = pieces.next().unwrap_or_default().to_string();
        for (index, piece) in pieces.enumerate() {
            line.push_str(parts.get(index).copied().unwrap_or_default());
            line.push_str(piece);
        }
        line
    }

    /// Tenths as a number with one decimal place.
    pub fn tenths(&self, value: u32) -> String {
        let point = match self.language {
            Language::English => '.',
            Language::German => ',',
        };
        format!("{}{point}{}", value / 10, value % 10)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use devilish_sim::campaign::ROSTER;
    use devilish_sim::{Difficulty, FighterDef, Tally};

    use super::*;

    fn assets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    fn german() -> Words {
        Words {
            language: Language::German,
            ..Words::load(&assets()).unwrap()
        }
    }

    /// Texts in quotes, without the tests of the file and without comments.
    fn quoted(source: &str) -> Vec<String> {
        let code = source.split("#[cfg(test)]").next().unwrap();
        let mut found = Vec::new();
        for line in code.lines().filter(|line| !line.trim().starts_with("//")) {
            let mut text: Option<String> = None;
            let mut letters = line.chars();
            while let Some(letter) = letters.next() {
                match (&mut text, letter) {
                    (Some(_), '"') => found.extend(text.take()),
                    (Some(text), '\\') => text.extend(letters.next()),
                    (Some(text), letter) => text.push(letter),
                    (None, '"') => text = Some(String::new()),
                    (None, _) => {}
                }
            }
        }
        found
    }

    #[test]
    fn everything_on_the_screen_is_translated() {
        let words = german();
        let mut texts = BTreeSet::new();
        // Texts for people begin with a capital letter or contain a space.
        let sources = [
            include_str!("pages.rs"),
            include_str!("hud.rs"),
            include_str!("flow.rs"),
            include_str!("school.rs"),
        ];
        for text in sources.into_iter().flat_map(quoted) {
            let spoken = text.chars().next().is_some_and(char::is_uppercase) || text.contains(' ');
            if spoken && text.chars().filter(|c| c.is_alphabetic()).count() > 2 {
                texts.insert(text);
            }
        }
        for def in ROSTER {
            let path = assets().join(format!("fighters/{def}.ron"));
            let def = FighterDef::from_ron(&std::fs::read_to_string(path).unwrap()).unwrap();
            texts.insert(def.name.clone());
            texts.insert(def.title.clone());
            texts.extend(def.moves.iter().map(|mv| mv.name.clone()));
            texts.extend(def.finishers().map(|scene| scene.name.clone()));
        }
        for (id, name, _) in crate::arena::ARENAS {
            texts.insert(name.into());
            let text = std::fs::read_to_string(assets().join(format!("arenas/{id}.ron"))).unwrap();
            let kill = text.split("name: \"").nth(1).unwrap();
            texts.insert(kill.split('"').next().unwrap().into());
        }
        texts.extend(Difficulty::ALL.map(|level| level.name().to_string()));
        texts.extend(Tally::default().lines().map(|(name, _)| name.to_string()));
        texts.extend(crate::controls::ACTIONS.map(|(name, _)| name.to_string()));
        // Values of the options and other single words.
        let small = "silent full reduced on off calm normal large low medium high ultra against";
        texts.extend(small.split(' ').map(String::from));
        let named = |text: &String| text.starts_with("CARGO") || text == "III";
        // Letters for initials, and the names of the highscore tables, which are put together.
        let own = |text: &String| text.starts_with("ABC") || text == "AAA" || text == "Arcade: {}";
        // Messages for the terminal.
        let report = |text: &String| text.ends_with("no story") || text.ends_with("{error}");
        texts.retain(|text| !named(text) && !own(text) && !report(text));
        let missing: Vec<_> = texts
            .iter()
            .filter(|text| words.find(text).is_none())
            .collect();
        assert!(missing.is_empty(), "{missing:#?}");
    }

    #[test]
    fn translations_keep_their_gaps() {
        for (english, german) in &german().german {
            let gaps = |text: &str| text.matches("{}").count();
            assert_eq!(gaps(english), gaps(german), "{english}");
            assert!(!german.trim().is_empty(), "{english}");
        }
    }

    #[test]
    fn texts_are_put_together() {
        let words = german();
        assert_eq!(words.fill("Round {}", &["II"]), "Runde II");
        assert_eq!(words.say("Arcade: Mercy"), "Arcade: Gnade");
        assert_eq!(words.say("unknown"), "unknown");
        assert_eq!(words.tenths(15), "1,5");
        let words = Words::load(&assets()).unwrap();
        assert_eq!(words.fill("Round {}", &["II"]), "Round II");
        assert_eq!(words.tenths(105), "10.5");
    }
}
