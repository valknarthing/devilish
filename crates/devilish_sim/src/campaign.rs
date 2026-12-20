//! Everything that outlasts a single match: the Arcade ladder, the Devil's chains, highscores.
//!
//! No files are touched here. The game stores [`Progress`] wherever it likes.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::rng::Rng;

/// All fighters in the order of the selection screen.
pub const ROSTER: [&str; 8] = [
    "lucifer", "hel", "lord", "queen", "marquis", "harpy", "reaper", DEVIL,
];
/// The endboss.
pub const DEVIL: &str = "devil";
/// Entries of a highscore table.
pub const TABLE: usize = 10;

/// Difficulty of the computer.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[allow(missing_docs)]
pub enum Level {
    Mercy,
    #[default]
    Penance,
    Torment,
    Perdition,
    Oblivion,
}

impl Level {
    /// From easy to hard.
    pub const ALL: [Self; 5] = [
        Self::Mercy,
        Self::Penance,
        Self::Torment,
        Self::Perdition,
        Self::Oblivion,
    ];

    /// Display name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Mercy => "Mercy",
            Self::Penance => "Penance",
            Self::Torment => "Torment",
            Self::Perdition => "Perdition",
            Self::Oblivion => "Oblivion",
        }
    }

    /// Skill of the computer, 0 to 100.
    pub const fn skill(self) -> u32 {
        [5, 25, 48, 70, 90][self as usize]
    }

    /// Score in percent.
    pub const fn bonus(self) -> u32 {
        [100, 150, 200, 250, 300][self as usize]
    }

    /// The next one in `direction`, without wrapping.
    pub fn step(self, direction: i32) -> Self {
        let next = (self as i32 + direction).clamp(0, 4);
        Self::ALL[next.unsigned_abs() as usize]
    }
}

/// One run through Arcade mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ladder {
    /// The player's fighter.
    pub fighter: String,
    /// Difficulty.
    pub level: Level,
    /// Everyone in the way. The Devil is always last.
    pub opponents: Vec<String>,
    /// Index of the current opponent.
    pub stage: usize,
    /// Points so far.
    pub score: u32,
    /// Continues used.
    pub continues: u32,
}

impl Ladder {
    /// Shuffles the opponents.
    pub fn new(fighter: &str, level: Level, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut opponents: Vec<String> = ROSTER
            .iter()
            .filter(|id| **id != DEVIL && **id != fighter)
            .map(ToString::to_string)
            .collect();
        for i in (1..opponents.len()).rev() {
            opponents.swap(i, rng.below(i as u32 + 1) as usize);
        }
        opponents.push(DEVIL.into());
        Self {
            fighter: fighter.into(),
            level,
            opponents,
            stage: 0,
            score: 0,
            continues: 0,
        }
    }

    /// The current opponent.
    pub fn opponent(&self) -> &str {
        &self.opponents[self.stage.min(self.opponents.len() - 1)]
    }

    /// True if the Devil is next.
    pub fn at_boss(&self) -> bool {
        self.stage + 1 >= self.opponents.len()
    }

    /// Opponents get better on the way up.
    pub fn skill(&self) -> u32 {
        (self.level.skill() + 2 * self.stage as u32).min(100)
    }

    /// Adds the points of a won match and climbs. Returns true if the Devil was beaten.
    pub fn win(&mut self, points: u32) -> bool {
        self.score += points;
        let done = self.at_boss();
        self.stage += usize::from(!done);
        done
    }

    /// Tries the same opponent again. The score starts over.
    pub fn continue_run(&mut self) {
        self.score = 0;
        self.continues += 1;
    }
}

/// An entry of a highscore table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Three letters.
    pub initials: String,
    /// Fighter ID.
    pub fighter: String,
    /// Points.
    pub points: u32,
    /// Opponents beaten.
    pub wins: u32,
}

/// What the player has achieved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    /// Fighters who finished Arcade mode.
    pub arcade_clears: BTreeSet<String>,
    /// Highscore tables by name, best entry first.
    pub tables: BTreeMap<String, Vec<Record>>,
}

impl Progress {
    /// Fighters who have to beat the Devil before anyone can play as the Devil.
    pub fn keepers() -> impl Iterator<Item = &'static str> {
        ROSTER.into_iter().filter(|id| *id != DEVIL)
    }

    /// True if the Devil can be chosen.
    pub fn devil_free(&self) -> bool {
        Self::keepers().all(|id| self.arcade_clears.contains(id))
    }

    /// Notes a finished Arcade run. Returns true if this one freed the Devil.
    pub fn clear(&mut self, fighter: &str) -> bool {
        let before = self.devil_free();
        self.arcade_clears.insert(fighter.into());
        !before && self.devil_free()
    }

    /// Place these points would take in a table, counted from 0.
    pub fn place(&self, table: &str, points: u32) -> Option<usize> {
        let entries = self.tables.get(table).map_or(&[][..], Vec::as_slice);
        // Whoever was first keeps the better place.
        let place = entries.iter().filter(|r| r.points >= points).count();
        (points > 0 && place < TABLE).then_some(place)
    }

    /// Adds an entry if it is good enough. Returns its place.
    pub fn enter(&mut self, table: &str, record: Record) -> Option<usize> {
        let place = self.place(table, record.points)?;
        let entries = self.tables.entry(table.into()).or_default();
        entries.insert(place, record);
        entries.truncate(TABLE);
        Some(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ladder_meets_everyone_once_and_ends_at_the_devil() {
        for fighter in ROSTER {
            let mut ladder = Ladder::new(fighter, Level::Torment, 4);
            let mut met = BTreeSet::new();
            loop {
                assert!(met.insert(ladder.opponent().to_owned()), "met twice");
                assert_eq!(ladder.at_boss(), ladder.opponent() == DEVIL);
                if ladder.win(100) {
                    break;
                }
            }
            let expected = if fighter == DEVIL { 8 } else { 7 };
            assert_eq!(met.len(), expected);
            assert!(fighter == DEVIL || !met.contains(fighter));
            assert_eq!(ladder.score, 100 * expected as u32);
        }
        assert_ne!(
            Ladder::new("hel", Level::Mercy, 1).opponents,
            Ladder::new("hel", Level::Mercy, 2).opponents
        );
    }

    #[test]
    fn continuing_costs_the_score_but_not_the_stage() {
        let mut ladder = Ladder::new("hel", Level::Mercy, 1);
        ladder.win(700);
        ladder.continue_run();
        assert_eq!((ladder.stage, ladder.score, ladder.continues), (1, 0, 1));
    }

    #[test]
    fn the_devil_needs_all_seven() {
        let mut progress = Progress::default();
        let keepers: Vec<_> = Progress::keepers().collect();
        assert_eq!(keepers.len(), 7);
        // Clearing with the Devil or the same fighter twice does not help.
        assert!(!progress.clear(DEVIL));
        for id in &keepers[..6] {
            assert!(!progress.clear(id) && !progress.clear(id));
        }
        assert!(!progress.devil_free());
        assert!(progress.clear(keepers[6]));
        assert!(progress.devil_free());
        assert!(!progress.clear(keepers[6]), "only announced once");
    }

    #[test]
    fn tables_keep_the_ten_best_in_order() {
        let mut progress = Progress::default();
        let record = |points| Record {
            initials: "AAA".into(),
            fighter: "hel".into(),
            points,
            wins: 1,
        };
        assert_eq!(progress.enter("t", record(0)), None);
        for points in [50, 70, 60, 10, 20, 30, 40, 80, 90, 100] {
            assert!(progress.enter("t", record(points)).is_some());
        }
        assert_eq!(progress.enter("t", record(10)), None, "no better than last");
        assert_eq!(
            progress.enter("t", record(100)),
            Some(1),
            "first come first"
        );
        let points: Vec<_> = progress.tables["t"].iter().map(|r| r.points).collect();
        assert_eq!(points, [100, 100, 90, 80, 70, 60, 50, 40, 30, 20]);
    }
}
