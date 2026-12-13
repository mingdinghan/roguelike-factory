//! Procedural sprite generation.
//!
//! Every sprite is a pure function of (name, seed): no clock, no files, no hash maps. The atlas
//! PNG and its manifest are therefore reproducible byte for byte, and CI regenerates and diffs
//! them. Validators reject sprites that are blank, off-palette or the wrong size, which is the
//! asset equivalent of a failing test.

use rf_core::Rng;
use serde::Serialize;

pub const TILE: usize = 16;
pub const ATLAS_COLUMNS: usize = 5;
pub const GENERATOR_VERSION: u32 = 1;
pub const ATLAS_SEED: u64 = 0x5EED_0001;

pub type Rgba = [u8; 4];

pub const CLEAR: Rgba = [0, 0, 0, 0];

/// The only colours a sprite may use besides fully transparent.
pub const PALETTE: [Rgba; 16] = [
    [20, 18, 28, 255],    // 0 near black
    [44, 40, 58, 255],    // 1 dark stone
    [74, 70, 92, 255],    // 2 stone
    [110, 106, 128, 255], // 3 light stone
    [150, 146, 164, 255], // 4 steel
    [200, 196, 210, 255], // 5 bright steel
    [96, 62, 40, 255],    // 6 brown
    [140, 98, 60, 255],   // 7 light brown
    [52, 110, 60, 255],   // 8 green
    [88, 160, 80, 255],   // 9 light green
    [40, 70, 130, 255],   // 10 blue
    [80, 130, 200, 255],  // 11 light blue
    [170, 50, 50, 255],   // 12 red
    [230, 90, 80, 255],   // 13 light red
    [232, 196, 80, 255],  // 14 gold
    [232, 190, 150, 255], // 15 skin
];

const C: [usize; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Every sprite the game knows. Content raws may only reference these names.
pub const SPRITES: [&str; 10] = [
    "wall",
    "floor",
    "exit",
    "player",
    "monster_rat",
    "monster_goblin",
    "monster_orc",
    "item_potion",
    "item_dagger",
    "item_sword",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite {
    pub name: &'static str,
    pub pixels: Vec<u8>, // TILE * TILE * 4, RGBA
}

struct Canvas {
    px: Vec<u8>,
}

impl Canvas {
    fn new() -> Self {
        Canvas {
            px: vec![0; TILE * TILE * 4],
        }
    }
    fn set(&mut self, x: i32, y: i32, color: usize) {
        if x < 0 || y < 0 || x >= TILE as i32 || y >= TILE as i32 {
            return;
        }
        let i = (y as usize * TILE + x as usize) * 4;
        self.px[i..i + 4].copy_from_slice(&PALETTE[C[color]]);
    }
    fn fill(&mut self, color: usize) {
        for y in 0..TILE as i32 {
            for x in 0..TILE as i32 {
                self.set(x, y, color);
            }
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: usize) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, color);
            }
        }
    }
    fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, color: usize) {
        for y in -ry..=ry {
            for x in -rx..=rx {
                if x * x * ry * ry + y * y * rx * rx <= rx * rx * ry * ry {
                    self.set(cx + x, cy + y, color);
                }
            }
        }
    }
    fn speckle(&mut self, rng: &mut Rng, count: u32, color: usize) {
        for _ in 0..count {
            let x = rng.range(0, TILE as i32 - 1);
            let y = rng.range(0, TILE as i32 - 1);
            self.set(x, y, color);
        }
    }
}

fn name_seed(name: &str) -> u64 {
    // FNV-1a over the name, so adding a sprite never changes another sprite's output.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in name.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Generate one sprite. Returns `None` for a name that is not in [`SPRITES`].
pub fn generate(name: &str, seed: u64) -> Option<Sprite> {
    let static_name = SPRITES.iter().find(|s| **s == name)?;
    let mut rng = Rng::seeded(seed ^ name_seed(name));
    let mut c = Canvas::new();
    match *static_name {
        "wall" => {
            c.fill(1);
            for row in 0..4 {
                let y = row * 4;
                c.rect(0, y, TILE as i32, 1, 0);
                let offset = if row % 2 == 0 { 0 } else { 4 };
                for k in 0..4 {
                    c.rect((offset + k * 8) % TILE as i32, y, 1, 4, 0);
                }
            }
            c.speckle(&mut rng, 14, 2);
        }
        "floor" => {
            c.fill(0);
            c.speckle(&mut rng, 10, 1);
            c.speckle(&mut rng, 3, 2);
        }
        "exit" => {
            c.fill(0);
            for step in 0..4 {
                let inset = step * 2;
                c.rect(
                    inset + 1,
                    inset + 1,
                    14 - inset * 2,
                    14 - inset * 2,
                    if step % 2 == 0 { 14 } else { 6 },
                );
            }
        }
        "player" => {
            c.ellipse(8, 4, 3, 3, 15);
            c.rect(5, 7, 6, 6, 10);
            c.rect(5, 13, 2, 2, 6);
            c.rect(9, 13, 2, 2, 6);
            c.rect(6, 4, 1, 1, 0);
            c.rect(9, 4, 1, 1, 0);
            c.speckle(&mut rng, 2, 11);
        }
        "monster_rat" => {
            c.ellipse(7, 10, 5, 3, 6);
            c.ellipse(12, 9, 2, 2, 7);
            c.rect(13, 8, 1, 1, 12);
            c.rect(1, 11, 3, 1, 7);
            c.speckle(&mut rng, 3, 0);
        }
        "monster_goblin" => {
            c.ellipse(8, 5, 3, 3, 9);
            c.rect(5, 8, 6, 5, 8);
            c.rect(5, 13, 2, 2, 6);
            c.rect(9, 13, 2, 2, 6);
            c.rect(2, 4, 2, 1, 9);
            c.rect(12, 4, 2, 1, 9);
            c.rect(6, 5, 1, 1, 13);
            c.rect(9, 5, 1, 1, 13);
            c.speckle(&mut rng, 3, 0);
        }
        "monster_orc" => {
            c.ellipse(8, 4, 4, 3, 8);
            c.rect(3, 7, 10, 7, 8);
            c.rect(3, 14, 3, 2, 0);
            c.rect(10, 14, 3, 2, 0);
            c.rect(6, 4, 1, 1, 13);
            c.rect(9, 4, 1, 1, 13);
            c.rect(6, 6, 1, 1, 5);
            c.rect(9, 6, 1, 1, 5);
            c.speckle(&mut rng, 5, 9);
        }
        "item_potion" => {
            c.rect(7, 2, 2, 3, 5);
            c.ellipse(8, 10, 4, 4, 12);
            c.ellipse(7, 9, 1, 1, 13);
            c.rect(6, 5, 4, 1, 4);
        }
        "item_dagger" => {
            for i in 0..9 {
                c.set(3 + i, 12 - i, 5);
                c.set(4 + i, 12 - i, 4);
            }
            c.rect(2, 12, 3, 2, 6);
            c.rect(4, 10, 3, 1, 14);
        }
        "item_sword" => {
            for i in 0..11 {
                c.set(3 + i, 12 - i, 5);
                c.set(4 + i, 12 - i, 4);
                c.set(4 + i, 13 - i, 3);
            }
            c.rect(1, 12, 4, 3, 6);
            c.rect(3, 9, 5, 1, 14);
        }
        _ => return None,
    }
    Some(Sprite {
        name: static_name,
        pixels: c.px,
    })
}

/// Generate every sprite in [`SPRITES`] order.
pub fn generate_all(seed: u64) -> Vec<Sprite> {
    SPRITES
        .iter()
        .map(|n| generate(n, seed).expect("every listed sprite has a generator"))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
pub enum AssetError {
    WrongSize { name: String, len: usize },
    OffPalette { name: String, x: usize, y: usize },
    TooEmpty { name: String, opaque: usize },
    TooFull { name: String, opaque: usize },
    Duplicate { a: String, b: String },
}

/// Reject sprites a human would reject on sight.
pub fn validate(sprite: &Sprite) -> Result<(), AssetError> {
    let name = sprite.name.to_string();
    if sprite.pixels.len() != TILE * TILE * 4 {
        return Err(AssetError::WrongSize {
            name,
            len: sprite.pixels.len(),
        });
    }
    let mut opaque = 0;
    for (i, px) in sprite.pixels.chunks_exact(4).enumerate() {
        if px[3] == 0 {
            continue;
        }
        opaque += 1;
        if !PALETTE.iter().any(|p| p[..] == *px) {
            return Err(AssetError::OffPalette {
                name,
                x: i % TILE,
                y: i / TILE,
            });
        }
    }
    if opaque < 12 {
        return Err(AssetError::TooEmpty { name, opaque });
    }
    Ok(())
}

/// Validate every sprite and make sure no two are identical.
pub fn validate_set(sprites: &[Sprite]) -> Result<(), AssetError> {
    for s in sprites {
        validate(s)?;
    }
    for (i, a) in sprites.iter().enumerate() {
        for b in &sprites[i + 1..] {
            if a.pixels == b.pixels {
                return Err(AssetError::Duplicate {
                    a: a.name.into(),
                    b: b.name.into(),
                });
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ManifestEntry {
    pub name: String,
    pub index: usize,
    pub x: usize,
    pub y: usize,
    pub size: usize,
    /// FNV-1a of the pixel bytes, hex. Lets a reviewer see which sprites changed.
    pub pixel_hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Manifest {
    pub generator_version: u32,
    pub seed: u64,
    pub tile_size: usize,
    pub columns: usize,
    pub atlas_width: usize,
    pub atlas_height: usize,
    pub sprites: Vec<ManifestEntry>,
}

fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub struct Atlas {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
    pub manifest: Manifest,
}

/// Pack sprites into a grid, left to right, top to bottom.
pub fn pack(sprites: &[Sprite], seed: u64) -> Atlas {
    let rows = sprites.len().div_ceil(ATLAS_COLUMNS);
    let (width, height) = (ATLAS_COLUMNS * TILE, rows * TILE);
    let mut rgba = vec![0u8; width * height * 4];
    let mut entries = Vec::new();
    for (index, s) in sprites.iter().enumerate() {
        let (gx, gy) = (
            (index % ATLAS_COLUMNS) * TILE,
            (index / ATLAS_COLUMNS) * TILE,
        );
        for y in 0..TILE {
            let src = &s.pixels[y * TILE * 4..(y + 1) * TILE * 4];
            let dst = ((gy + y) * width + gx) * 4;
            rgba[dst..dst + TILE * 4].copy_from_slice(src);
        }
        entries.push(ManifestEntry {
            name: s.name.to_string(),
            index,
            x: gx,
            y: gy,
            size: TILE,
            pixel_hash: format!("{:016x}", fnv(&s.pixels)),
        });
    }
    Atlas {
        width,
        height,
        rgba,
        manifest: Manifest {
            generator_version: GENERATOR_VERSION,
            seed,
            tile_size: TILE,
            columns: ATLAS_COLUMNS,
            atlas_width: width,
            atlas_height: height,
            sprites: entries,
        },
    }
}

/// Encode the atlas as PNG. The encoder is deterministic for fixed settings.
pub fn encode_png(atlas: &Atlas) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, atlas.width as u32, atlas.height as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&atlas.rgba)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_bytes() {
        assert_eq!(generate_all(ATLAS_SEED), generate_all(ATLAS_SEED));
        let a = encode_png(&pack(&generate_all(ATLAS_SEED), ATLAS_SEED)).expect("png");
        let b = encode_png(&pack(&generate_all(ATLAS_SEED), ATLAS_SEED)).expect("png");
        assert_eq!(a, b);
    }

    #[test]
    fn every_sprite_validates() {
        validate_set(&generate_all(ATLAS_SEED)).expect("generated set is valid");
    }

    #[test]
    fn validation_holds_across_seeds() {
        for seed in 0..50u64 {
            validate_set(&generate_all(seed)).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
        }
    }

    #[test]
    fn unknown_name_has_no_generator() {
        assert!(generate("monster_dragon", 1).is_none());
    }

    #[test]
    fn off_palette_pixel_is_rejected() {
        let mut s = generate("wall", 1).expect("wall");
        s.pixels[0..4].copy_from_slice(&[1, 2, 3, 255]);
        assert!(matches!(
            validate(&s),
            Err(AssetError::OffPalette { x: 0, y: 0, .. })
        ));
    }

    #[test]
    fn blank_sprite_is_rejected() {
        let s = Sprite {
            name: "wall",
            pixels: vec![0; TILE * TILE * 4],
        };
        assert!(matches!(validate(&s), Err(AssetError::TooEmpty { .. })));
    }

    #[test]
    fn wrong_size_is_rejected() {
        let s = Sprite {
            name: "wall",
            pixels: vec![0; 10],
        };
        assert!(matches!(validate(&s), Err(AssetError::WrongSize { .. })));
    }

    #[test]
    fn manifest_describes_the_atlas() {
        let atlas = pack(&generate_all(ATLAS_SEED), ATLAS_SEED);
        assert_eq!(atlas.manifest.sprites.len(), SPRITES.len());
        assert_eq!(atlas.width, ATLAS_COLUMNS * TILE);
        assert_eq!(atlas.height, SPRITES.len().div_ceil(ATLAS_COLUMNS) * TILE);
        assert_eq!(atlas.rgba.len(), atlas.width * atlas.height * 4);
    }

    #[test]
    fn png_round_trips() {
        let atlas = pack(&generate_all(ATLAS_SEED), ATLAS_SEED);
        let bytes = encode_png(&atlas).expect("png");
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().expect("header");
        let mut buf = vec![0; reader.output_buffer_size().expect("size")];
        let info = reader.next_frame(&mut buf).expect("frame");
        assert_eq!(
            (info.width as usize, info.height as usize),
            (atlas.width, atlas.height)
        );
        assert_eq!(&buf[..info.buffer_size()], &atlas.rgba[..]);
    }

    /// The cross-crate guarantee: every sprite the raws name can actually be generated.
    #[test]
    fn shipped_content_only_names_generated_sprites() {
        rf_content::Raws::embedded(&SPRITES).expect("raws reference only known sprites");
    }
}
