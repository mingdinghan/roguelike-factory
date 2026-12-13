//! Regenerate the atlas and manifest: `cargo run -p rf-assets --bin gen_assets -- assets/generated`
//! CI runs this and fails if the output differs from what is committed.

use rf_assets::{ATLAS_SEED, encode_png, generate_all, pack, validate_set};
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .unwrap_or_else(|| "assets/generated".into()),
    );
    let sprites = generate_all(ATLAS_SEED);
    if let Err(e) = validate_set(&sprites) {
        eprintln!("asset validation failed: {e:?}");
        std::process::exit(1);
    }
    let atlas = pack(&sprites, ATLAS_SEED);
    let png = encode_png(&atlas).expect("encode png");
    let manifest = serde_json::to_string_pretty(&atlas.manifest).expect("manifest json");
    std::fs::create_dir_all(&out_dir).expect("create output dir");
    std::fs::write(out_dir.join("atlas.png"), png).expect("write atlas.png");
    std::fs::write(out_dir.join("manifest.json"), manifest + "\n").expect("write manifest.json");
    println!("wrote {} sprites to {}", sprites.len(), out_dir.display());
}
