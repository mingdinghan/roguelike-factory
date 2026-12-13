//! Thin Bevy front end. It owns pixels and key presses; `rf_core::Game` owns every rule.
//! Nothing here may change game state except by calling `Game::step` with an `Input`.

use bevy::prelude::*;
use rf_assets::{ATLAS_COLUMNS, SPRITES, TILE};
use rf_autoplay::{MAP_HEIGHT, MAP_WIDTH, new_game};
use rf_core::{Direction, Game, Input, Status, TileKind};

const SCALE: f32 = 2.0;
const SEED: u64 = 42;

#[derive(Resource)]
struct GameRes(Game);

#[derive(Component)]
struct PlayerSprite;

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(ImagePlugin::default_nearest())
                .set(AssetPlugin {
                    file_path: "assets".into(),
                    ..default()
                }),
        )
        .add_systems(Startup, setup)
        .add_systems(Update, (handle_input, sync_player).chain())
        .run();
}

fn sprite_index(name: &str) -> usize {
    SPRITES
        .iter()
        .position(|s| *s == name)
        .expect("sprite name is in the atlas")
}

fn world_pos(x: i32, y: i32) -> Vec3 {
    let size = TILE as f32 * SCALE;
    let ox = -(MAP_WIDTH as f32) * size / 2.0;
    let oy = (MAP_HEIGHT as f32) * size / 2.0;
    Vec3::new(ox + x as f32 * size, oy - y as f32 * size, 0.0)
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
) {
    let mut game = new_game(SEED).expect("seed produces a map");
    let texture: Handle<Image> = asset_server.load("generated/atlas.png");
    let rows = SPRITES.len().div_ceil(ATLAS_COLUMNS) as u32;
    let layout = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(TILE as u32),
        ATLAS_COLUMNS as u32,
        rows,
        None,
        None,
    ));

    commands.spawn(Camera2d);

    let tile_sprite = |index: usize| Sprite {
        custom_size: Some(Vec2::splat(TILE as f32 * SCALE)),
        ..Sprite::from_atlas_image(
            texture.clone(),
            TextureAtlas {
                layout: layout.clone(),
                index,
            },
        )
    };

    let map = game.map();
    for y in 0..map.height {
        for x in 0..map.width {
            let name = match map.get(x, y) {
                Some(TileKind::Floor) => "floor",
                Some(TileKind::Exit) => "exit",
                _ => "wall",
            };
            commands.spawn((
                tile_sprite(sprite_index(name)),
                Transform::from_translation(world_pos(x, y)),
            ));
        }
    }

    let (px, py) = game.player_position();
    commands.spawn((
        PlayerSprite,
        tile_sprite(sprite_index("player")),
        Transform::from_translation(world_pos(px, py) + Vec3::Z),
    ));
    commands.insert_resource(GameRes(game));
}

fn handle_input(keys: Res<ButtonInput<KeyCode>>, mut game: ResMut<GameRes>) {
    if game.0.status() == Status::Won {
        return;
    }
    let input = if keys.just_pressed(KeyCode::ArrowUp) || keys.just_pressed(KeyCode::KeyW) {
        Some(Input::Move(Direction::North))
    } else if keys.just_pressed(KeyCode::ArrowRight) || keys.just_pressed(KeyCode::KeyD) {
        Some(Input::Move(Direction::East))
    } else if keys.just_pressed(KeyCode::ArrowDown) || keys.just_pressed(KeyCode::KeyS) {
        Some(Input::Move(Direction::South))
    } else if keys.just_pressed(KeyCode::ArrowLeft) || keys.just_pressed(KeyCode::KeyA) {
        Some(Input::Move(Direction::West))
    } else if keys.just_pressed(KeyCode::Space) {
        Some(Input::Wait)
    } else {
        None
    };
    if let Some(input) = input {
        game.0.step(input);
    }
}

fn sync_player(mut game: ResMut<GameRes>, mut query: Query<&mut Transform, With<PlayerSprite>>) {
    let (x, y) = game.0.player_position();
    for mut t in &mut query {
        t.translation = world_pos(x, y) + Vec3::Z;
        // The camera follows the player so the whole 80x50 map need not fit on screen.
    }
}
