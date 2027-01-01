//! Who plays, and how their games went.

use crate::art::PIECES;
use crate::score::{Exercise, Level};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    pub fn other(self) -> Hand {
        if self == Hand::Left { Hand::Right } else { Hand::Left }
    }
    pub fn name(self) -> &'static str {
        if self == Hand::Left { "left" } else { "right" }
    }
    fn named(s: &str) -> Option<Hand> {
        [Hand::Left, Hand::Right].into_iter().find(|h| h.name() == s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Player {
    /// What their games are filed under. Stays the same when the name changes.
    pub id: String,
    pub name: String,
    /// The hand they usually draw with.
    pub hand: Hand,
    /// How much is asked of them in a party.
    pub level: Level,
    /// Their piece, an index into `art::PIECES`. None until they have chosen.
    pub piece: Option<usize>,
}

impl Player {
    pub fn new(name: &str, hand: Hand) -> Player {
        Player { id: name.to_string(), name: name.to_string(), hand, level: Level::Big, piece: None }
    }
}

/// How a level is called in a party.
pub fn level_name(level: Level) -> &'static str {
    match level { Level::Big => "Easy", Level::Medium => "Medium", Level::Small => "Hard" }
}

/// The profiles as the tablet keeps them: one a line, tab separated.
pub fn write_profiles(players: &[Player]) -> String {
    players.iter().map(|p| format!("{}\t{}\t{:?}\t{}\t{}\n", p.id, p.hand.name(), p.level, p.piece.map_or("-", |i| PIECES[i].0), p.name)).collect()
}

pub fn read_profiles(text: &str) -> Vec<Player> {
    text.lines().filter_map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let [id, hand, level, piece, name] = f[..] else { return None };
        Some(Player {
            id: id.to_string(),
            name: name.to_string(),
            hand: Hand::named(hand)?,
            level: Level::ALL.into_iter().find(|v| format!("{v:?}") == level)?,
            piece: PIECES.iter().position(|p| p.0 == piece),
        })
    }).take(MOST).collect()
}

/// The most players the first screen has room for.
pub const MOST: usize = 8;

/// One player a line: a name, then `left` or `right`. Empty lines and lines
/// starting with # are skipped.
pub fn players(text: &str) -> Vec<Player> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (name, hand) = l.rsplit_once(char::is_whitespace)?;
            Some(Player::new(name.trim(), Hand::named(hand)?))
        })
        .take(MOST)
        .collect()
}

/// A finished game of ten lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Played {
    pub player: String,
    pub hand: Hand,
    pub exercise: Exercise,
    pub level: Level,
    /// Out of 30, counting the best try at each line.
    pub stars: usize,
    /// How many lines got three stars at the first try.
    pub first: usize,
}

impl Played {
    /// Everything but the results is the same, so the results can be compared.
    pub fn like(&self, o: &Played) -> bool {
        self.player == o.player && self.hand == o.hand && self.exercise == o.exercise && self.level == o.level
    }

    pub fn to_line(&self, at: u64) -> String {
        format!("{at}\t{}\t{}\t{:?}\t{:?}\t{}\t{}\n", self.player, self.hand.name(), self.exercise, self.level, self.stars, self.first)
    }
}

/// Games written with `to_line`, oldest first. Lines that make no sense are skipped.
pub fn history(text: &str) -> Vec<Played> {
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [_, player, hand, exercise, level, stars, first] = f[..] else { return None };
            Some(Played {
                player: player.to_string(),
                hand: Hand::named(hand)?,
                exercise: Exercise::ALL.into_iter().find(|e| format!("{e:?}") == exercise)?,
                level: Level::ALL.into_iter().find(|v| format!("{v:?}") == level)?,
                stars: stars.parse().ok()?,
                first: first.parse().ok()?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_players() {
        let p = players("# who\n\nP left\n  Aunt Q   right \nnonsense\nR sideways\n");
        let as_text: Vec<_> = p.iter().map(|p| (p.name.as_str(), p.hand)).collect();
        assert_eq!(as_text, [("P", Hand::Left), ("Aunt Q", Hand::Right)]);
        assert_eq!(players(&"P left\n".repeat(20)).len(), MOST);
    }
    #[test]
    fn profiles_survive_writing_and_reading() {
        let mut p = players("P left\nAunt Q right");
        (p[1].piece, p[1].level, p[1].name) = (Some(3), Level::Small, "Queenie B".into());
        assert_eq!(read_profiles(&format!("rubbish\n{}", write_profiles(&p))), p);
        assert!(p[0].piece.is_none() && p[1].id == "Aunt Q");
    }
    #[test]
    fn games_survive_writing_and_reading() {
        let g = Played { player: "Aunt Q".into(), hand: Hand::Left, exercise: Exercise::Ghost, level: Level::Medium, stars: 24, first: 3 };
        assert_eq!(history(&format!("{}half a line\t3\n{}", g.to_line(5), g.to_line(6))), [g.clone(), g]);
    }
}
