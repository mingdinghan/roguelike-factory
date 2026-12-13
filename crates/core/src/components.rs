use bevy_ecs::prelude::Component;

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub x: i32,
    pub y: i32,
}

/// Stable identity used for ordering and hashing. Entity ids are not stable across runs
/// of different code paths, so state that must be reproducible sorts by this instead.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct StableId(pub u32);

#[derive(Component, Clone, Copy, Debug)]
pub struct Player;

#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Name(pub String);

/// A tile id from the generated atlas manifest (for example `"player"`).
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct Renderable {
    pub tile: String,
}
