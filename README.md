<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="CustomLock+ logo" width="96" height="96" />
  <h1>CustomLock+</h1>
  <p>Open-source Windows VPK mod studio for Valve's Deadlock.</p>
  <p>
    <a href="#download">Download</a> &middot;
    <a href="#features">Features</a> &middot;
    <a href="#how-it-works">How It Works</a> &middot;
    <a href="#building-from-source">Build from Source</a> &middot;
    <a href="LICENSE">MIT License</a>
  </p>
</div>

---

CustomLock+ builds and installs standard Source 2 `pakXX_dir.vpk` addons directly from your local Deadlock installation. No licenses, no subscriptions, no telemetry, no DLL injection, and no game memory edits.

## Download

Grab the latest Windows build from the [Releases](https://github.com/cravvnn/CustomLockPlus/releases) page:

- **Installer (`CustomLock+_1.0.1_x64-setup.exe`)**: Standard Windows installer with Start Menu shortcut and normal Windows uninstall.
- **Portable (`CustomLock+_1.0.1_x64-portable.zip`)**: Extract and run `customlock-plus.exe` directly with no installation step.

> **Note on Windows SmartScreen:** Release binaries are currently unsigned. On first launch, Windows may show *"Windows protected your PC"*. Click **More info → Run anyway**, or build directly from source below.

## Features

### Visuals
- **Hero color**: Recolor every playable hero to any RGB color and brightness, in **Original** (keeps metal shading and specular contrast) or **Matte** (flat, uniform visibility) finish.
- **Soul orbs**: Choose one color for all orbs or separate colors for Ally (secure) and Enemy (deny) orbs.
- **Outlines**: Separate full-opacity Enemy and Ally outline colors via `scripts/generic_data.vdata_c` (100% VPK-safe without `gameinfo.gi` ConVar overrides).
- **Map textures**: Flattens Midtown's world, architecture, and prop textures (color, normal, roughness, metalness, AO, and displacement) into lightweight 4x4 reflectivity-matched surfaces for cleaner visibility and lower VRAM use.
- **Galaxy sky**: Procedural 6-face seamless starfield and nebula cubemap replacing Midtown dusk, winter, and seasonal skyboxes.

### HUD & Aim
- **Enemy & Ally health bars**: Custom overhead health bar colors across Panorama styles and unit status data.
- **Vindicta scope**: Removes the black scope border while keeping your reticle, zoom magnification, and charge indicator.

### Audio (Built-in & Custom WAV / MP3 / OGG / FLAC)
- **Hit sounds**: 13 original synthesized combos, independent Body Shot and Headshot mixing, or custom audio files across Deadlock's hit indicator events.
- **Gameplay cues**: 10 original synthesized presets each plus custom audio import for **Ability point (AP)**, **Wall jump**, **Wooden crates & holiday gifts**, **Heavy crates**, and **Golden statues**, with live PCM16 waveform and instant audio preview.

### Safe Addon Workflow
- **Live previews from your own game files**: Hero models, portraits, Vindicta's scope overlay, and Midtown's surface palette are read locally from your own `pak01_dir.vpk` at runtime. No copyrighted game assets are bundled in the app or repository.
- **Stage and swap on exit**: Automatically detects if `deadlock.exe` is running. Changes stage safely and swap into `citadel/addons/` automatically when Deadlock closes using native Win32 process synchronization (`WaitForSingleObject`, zero polling).
- **One-click Launch Deadlock**: Launch straight through Steam (`steam://rungameid/1422450`) when the game is closed.
- **Conflict scanner & priority swap**: Detects other `pak*_dir.vpk` addons overlapping your active mods. Promote CustomLock+ to `pak01_dir.vpk` in one click while keeping other mods (such as CompLock) active, or move a conflicting VPK non-destructively to `citadel/addons_disabled`.
- **Verified in-app updates**: Background metadata check against GitHub Releases (toggleable under Settings). Nothing downloads or installs until you click **Update now**, every download is SHA-256 verified before touching disk, and both NSIS installer and Portable copies update cleanly at the same path.
- **Post-patch 1-click repair & read-only `gameinfo.gi` support**: Automatically detects when a Deadlock update resets `gameinfo.gi` and offers a 1-click **Re-enable mods** banner without rebuilding your VPK; preserves read-only `gameinfo.gi` attributes safely.
- **Review before Apply & 12-step Restore**: Shows exact file counts and target VPK before writing atomically, backs up `gameinfo.gi` once before mounting `citadel/addons` above `citadel`, and keeps 12 snapshots for one-click rollback.
- **Starter Presets, Loadout Codes & Export**: Includes built-in starter presets, 1-line `CLP1:` shareable loadout codes (with local audio paths stripped), JSON profiles, standalone VPK export, and redacted debug info copy.

## VPK Safety

CustomLock+ only generates standard Source 2 `.vpk` archives under `game/citadel/addons/` and ensures `Game citadel/addons` is listed under `SearchPaths` in `game/citadel/gameinfo.gi`. It never injects `ConVars` into `gameinfo.gi`, never hooks the game process, never touches memory, and works on standard Steam launches without `-dev` or `-insecure`.

## How It Works

Instead of shipping pre-patched Valve files that break whenever Deadlock updates, CustomLock+ embeds a pure-Rust Source 2 binary engine under [`src-tauri/src/source2/`](src-tauri/src/source2/):

| Module | Purpose |
| --- | --- |
| `vpk.rs` | Multi-archive VPK v1/v2 reader and VPK v2 writer with full CRC32 and MD5 verification |
| `resource.rs` | 16-byte aligned ValveResource container parser and serializer |
| `kv3.rs` | BinaryKV3 v4/v5 decompressor (Uncompressed, LZ4, Zstd) and surgical in-place patcher |
| `vtex.rs` | Fast header reflectivity reader and RGBA8888 2D / 6-face cubemap `.vtex_c` writer |
| `vcss.rs` | Panorama Style `.vcss_c` reader/writer with CRC32 recomputation |
| `vsnd.rs` | Source 2 Sound v5 (`CVoiceContainerDefault`, PCM16) `.vsnd_c` writer |

Because hero textures, world surfaces, skyboxes, and game data are discovered directly from your local `game/citadel/pak01_dir.vpk`, routine patches and new heroes work automatically.

## Building from Source

### Requirements
- Windows 10/11 (x64) with WebView2 (pre-installed on modern Windows)
- [Rust](https://rustup.rs/) 1.80+
- [Bun](https://bun.sh/) (or Node.js 20+)

### Commands

```powershell
bun install
bun run build
bun run tauri build
```

Built outputs appear at:
- `src-tauri/target/release/customlock-plus.exe`
- `src-tauri/target/release/bundle/nsis/CustomLock+_1.0.1_x64-setup.exe`

Run the Rust backend test suite (automatically runs full 14-mod VPK verification when Deadlock is installed locally):

```powershell
cd src-tauri
cargo test --lib --release
```

## License

Released under the [MIT License](LICENSE). CustomLock+ is an independent community project and is not affiliated with or endorsed by Valve Corporation.
