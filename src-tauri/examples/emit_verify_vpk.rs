use std::path::PathBuf;
use customlock_plus_lib::manager::steam::{detect_deadlock_dir, game_vpk_path};
use customlock_plus_lib::mods::builder::build_all_mods;
use customlock_plus_lib::mods::config::ModConfig;
use customlock_plus_lib::source2::vpk::{write_vpk, VpkPackage};

fn main() {
    let out_path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .expect("pass output vpk path");
    let root = detect_deadlock_dir().expect("Deadlock install not found");
    let pkg = VpkPackage::open(game_vpk_path(&root)).expect("open game pak01_dir.vpk");

    let mut cfg = ModConfig::default();
    cfg.hero_color.enabled = true;
    cfg.hero_color.hex = "#FFFF00".into();
    cfg.hero_color.finish = "original".into();
    cfg.enemy_health_bar.enabled = true;
    cfg.enemy_health_bar.hex = "#00F5FF".into();
    cfg.ally_health_bar.enabled = true;
    cfg.ally_health_bar.hex = "#FFE066".into();
    cfg.soul_orbs.enabled = true;
    cfg.soul_orbs.mode = "per_team".into();
    cfg.soul_orbs.hex = "#FF00FF".into();
    cfg.soul_orbs.enemy_hex = "#FF4422".into();
    cfg.outlines.enabled = true;
    cfg.outlines.style = "thick".into();
    cfg.outlines.enemy_hex = "#FFFF00".into();
    cfg.outlines.ally_hex = "#00FFFF".into();
    cfg.map_textures.enabled = true;
    cfg.galaxy_sky.enabled = true;
    cfg.vindicta_scope.enabled = true;
    cfg.hit_sounds.enabled = true;
    cfg.level_up_sound.enabled = true;
    cfg.wall_jump_sound.enabled = true;
    cfg.wooden_crates_sound.enabled = true;
    cfg.heavy_crates_sound.enabled = true;
    cfg.golden_statues_sound.enabled = true;

    let built = build_all_mods(&pkg, &cfg).expect("build all mods");
    write_vpk(&out_path, &built.files).expect("write vpk");
    println!("Wrote {} files to {}", built.files.len(), out_path.display());
    for s in &built.summaries {
        println!("  - {:20} : {} files", s.label, s.file_count);
    }
}
