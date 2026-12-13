//! Content raws.
//!
//! The Rust Roguelike Tutorial warns about bad raws and carries on. Here a bad raw is an error:
//! unknown fields, duplicate names, empty depth ranges, zero weights and unknown sprite names
//! all fail validation, and CI runs validation on every change.

use rf_core::Rng;
use serde::Deserialize;

const MONSTERS_JSON: &str = include_str!("../../../data/raws/monsters.json");
const ITEMS_JSON: &str = include_str!("../../../data/raws/items.json");

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MonsterRaw {
    pub name: String,
    pub sprite: String,
    pub hp: i32,
    pub power: i32,
    pub defense: i32,
    pub min_depth: u32,
    pub max_depth: u32,
    pub weight: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ItemEffect {
    Heal(i32),
    Melee(i32),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemRaw {
    pub name: String,
    pub sprite: String,
    pub effect: ItemEffect,
    pub min_depth: u32,
    pub max_depth: u32,
    pub weight: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raws {
    pub monsters: Vec<MonsterRaw>,
    pub items: Vec<ItemRaw>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RawsError {
    Parse {
        file: &'static str,
        message: String,
    },
    Invalid {
        file: &'static str,
        entry: String,
        problem: String,
    },
}

impl std::fmt::Display for RawsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RawsError::Parse { file, message } => write!(f, "{file}: {message}"),
            RawsError::Invalid {
                file,
                entry,
                problem,
            } => write!(f, "{file}: '{entry}': {problem}"),
        }
    }
}

impl std::error::Error for RawsError {}

impl Raws {
    /// Parse and validate raw JSON text. `known_sprites` is the list of sprite names the asset
    /// pipeline can produce, so a typo cannot reach the renderer.
    pub fn from_json(
        monsters: &str,
        items: &str,
        known_sprites: &[&str],
    ) -> Result<Raws, RawsError> {
        let monsters: Vec<MonsterRaw> =
            serde_json::from_str(monsters).map_err(|e| RawsError::Parse {
                file: "monsters.json",
                message: e.to_string(),
            })?;
        let items: Vec<ItemRaw> = serde_json::from_str(items).map_err(|e| RawsError::Parse {
            file: "items.json",
            message: e.to_string(),
        })?;
        let raws = Raws { monsters, items };
        raws.validate(known_sprites)?;
        Ok(raws)
    }

    /// The raws shipped in the repository.
    pub fn embedded(known_sprites: &[&str]) -> Result<Raws, RawsError> {
        Raws::from_json(MONSTERS_JSON, ITEMS_JSON, known_sprites)
    }

    fn validate(&self, known_sprites: &[&str]) -> Result<(), RawsError> {
        let mut seen: Vec<&str> = Vec::new();
        let invalid = |file: &'static str, entry: &str, problem: &str| RawsError::Invalid {
            file,
            entry: entry.to_string(),
            problem: problem.to_string(),
        };
        for m in &self.monsters {
            let f = "monsters.json";
            if m.name.trim().is_empty() {
                return Err(invalid(f, &m.name, "empty name"));
            }
            if seen.contains(&m.name.as_str()) {
                return Err(invalid(f, &m.name, "duplicate name"));
            }
            seen.push(&m.name);
            if m.hp <= 0 {
                return Err(invalid(f, &m.name, "hp must be positive"));
            }
            if m.min_depth == 0 || m.min_depth > m.max_depth {
                return Err(invalid(f, &m.name, "depth range is empty or starts at 0"));
            }
            if m.weight == 0 {
                return Err(invalid(f, &m.name, "weight must be positive"));
            }
            if !known_sprites.contains(&m.sprite.as_str()) {
                return Err(invalid(
                    f,
                    &m.name,
                    &format!("unknown sprite '{}'", m.sprite),
                ));
            }
        }
        for i in &self.items {
            let f = "items.json";
            if i.name.trim().is_empty() {
                return Err(invalid(f, &i.name, "empty name"));
            }
            if seen.contains(&i.name.as_str()) {
                return Err(invalid(f, &i.name, "duplicate name"));
            }
            seen.push(&i.name);
            if i.min_depth == 0 || i.min_depth > i.max_depth {
                return Err(invalid(f, &i.name, "depth range is empty or starts at 0"));
            }
            if i.weight == 0 {
                return Err(invalid(f, &i.name, "weight must be positive"));
            }
            if !known_sprites.contains(&i.sprite.as_str()) {
                return Err(invalid(
                    f,
                    &i.name,
                    &format!("unknown sprite '{}'", i.sprite),
                ));
            }
        }
        Ok(())
    }

    /// Monsters that may appear at `depth`, in file order.
    pub fn monsters_at(&self, depth: u32) -> Vec<&MonsterRaw> {
        self.monsters
            .iter()
            .filter(|m| (m.min_depth..=m.max_depth).contains(&depth))
            .collect()
    }

    pub fn items_at(&self, depth: u32) -> Vec<&ItemRaw> {
        self.items
            .iter()
            .filter(|i| (i.min_depth..=i.max_depth).contains(&depth))
            .collect()
    }

    /// Pick a monster by weight. `None` when nothing is eligible at this depth.
    pub fn pick_monster(&self, rng: &mut Rng, depth: u32) -> Option<&MonsterRaw> {
        let pool = self.monsters_at(depth);
        pick_weighted(rng, &pool, |m| m.weight)
    }

    pub fn pick_item(&self, rng: &mut Rng, depth: u32) -> Option<&ItemRaw> {
        let pool = self.items_at(depth);
        pick_weighted(rng, &pool, |i| i.weight)
    }
}

fn pick_weighted<'a, T>(
    rng: &mut Rng,
    pool: &[&'a T],
    weight: impl Fn(&T) -> u32,
) -> Option<&'a T> {
    let total: u32 = pool.iter().map(|t| weight(t)).sum();
    if total == 0 {
        return None;
    }
    let mut roll = rng.range(0, total as i32 - 1) as u32;
    for t in pool {
        let w = weight(t);
        if roll < w {
            return Some(t);
        }
        roll -= w;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPRITES: [&str; 6] = [
        "monster_rat",
        "monster_goblin",
        "monster_orc",
        "item_potion",
        "item_dagger",
        "item_sword",
    ];

    #[test]
    fn shipped_raws_are_valid() {
        let raws = Raws::embedded(&SPRITES).expect("shipped raws validate");
        assert_eq!(raws.monsters.len(), 3);
        assert_eq!(raws.items.len(), 3);
    }

    fn monsters_with(entry: &str) -> String {
        format!("[{entry}]")
    }

    const ONE_ITEM: &str = r#"[{"name":"P","sprite":"item_potion","effect":{"Heal":1},"min_depth":1,"max_depth":2,"weight":1}]"#;

    #[test]
    fn unknown_field_is_rejected() {
        let m = monsters_with(
            r#"{"name":"A","sprite":"monster_rat","hp":1,"power":1,"defense":0,"min_depth":1,"max_depth":1,"weight":1,"colour":"red"}"#,
        );
        assert!(matches!(
            Raws::from_json(&m, ONE_ITEM, &SPRITES),
            Err(RawsError::Parse { .. })
        ));
    }

    #[test]
    fn unknown_sprite_is_rejected() {
        let m = monsters_with(
            r#"{"name":"A","sprite":"monster_dragon","hp":1,"power":1,"defense":0,"min_depth":1,"max_depth":1,"weight":1}"#,
        );
        let err = Raws::from_json(&m, ONE_ITEM, &SPRITES).unwrap_err();
        assert!(err.to_string().contains("unknown sprite"), "{err}");
    }

    #[test]
    fn duplicate_names_are_rejected() {
        let one = r#"{"name":"A","sprite":"monster_rat","hp":1,"power":1,"defense":0,"min_depth":1,"max_depth":1,"weight":1}"#;
        let m = format!("[{one},{one}]");
        let err = Raws::from_json(&m, ONE_ITEM, &SPRITES).unwrap_err();
        assert!(err.to_string().contains("duplicate"), "{err}");
    }

    #[test]
    fn empty_depth_range_is_rejected() {
        let m = monsters_with(
            r#"{"name":"A","sprite":"monster_rat","hp":1,"power":1,"defense":0,"min_depth":3,"max_depth":2,"weight":1}"#,
        );
        assert!(Raws::from_json(&m, ONE_ITEM, &SPRITES).is_err());
    }

    #[test]
    fn spawn_picks_respect_depth() {
        let raws = Raws::embedded(&SPRITES).expect("valid");
        let mut rng = Rng::seeded(1);
        for _ in 0..200 {
            let m = raws
                .pick_monster(&mut rng, 1)
                .expect("something spawns at depth 1");
            assert_eq!(m.name, "Rat");
        }
        assert!(raws.pick_monster(&mut rng, 99).is_none());
    }

    #[test]
    fn spawn_picks_are_deterministic_and_weighted() {
        let raws = Raws::embedded(&SPRITES).expect("valid");
        let run = |seed| {
            let mut rng = Rng::seeded(seed);
            (0..50)
                .map(|_| {
                    raws.pick_monster(&mut rng, 4)
                        .expect("eligible")
                        .name
                        .clone()
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(run(9), run(9));
        // Depth 4 allows Goblin (8), Orc (5) and none other, so both should show up over many picks.
        let picks = run(9);
        assert!(picks.iter().any(|n| n == "Goblin") && picks.iter().any(|n| n == "Orc"));
    }
}
