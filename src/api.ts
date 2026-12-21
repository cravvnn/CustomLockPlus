import { invoke } from "@tauri-apps/api/core";
import { listen, UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  APP_VERSION,
  AppBootstrap,
  ApplyResult,
  AvailableUpdate,
  DeadlockStatus,
  DEFAULT_CONFIG,
  ModConfig,
  PreviewAssets,
  ReviewPlan,
  SoundPreview,
  SoundWaveform,
  StagedOperation,
  UpdateCheckResult,
  UpdateProgress,
} from "./state/types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function bootstrapState(overrideDir?: string): Promise<AppBootstrap> {
  if (!isTauriRuntime()) {
    return mockBootstrap();
  }
  return invoke<AppBootstrap>("bootstrap_state", {
    overrideDir: overrideDir ?? null,
  });
}

export async function getPreviewAssets(deadlockDir: string): Promise<PreviewAssets> {
  if (!isTauriRuntime()) {
    return mockPreviewAssets();
  }
  return invoke<PreviewAssets>("get_preview_assets", { deadlockDir });
}

export async function getDeadlockStatus(
  deadlockDir: string | null
): Promise<DeadlockStatus> {
  if (!isTauriRuntime()) {
    return { running: false, staged: null, committedSummary: null };
  }
  return invoke<DeadlockStatus>("get_deadlock_status", { deadlockDir });
}

export async function cancelStagedApply(deadlockDir: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("cancel_staged_apply", { deadlockDir });
}

export async function launchDeadlock(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("launch_deadlock");
}

export async function openReleasesPage(url?: string): Promise<void> {
  const target = url ?? "https://github.com/cravvnn/CustomLockPlus/releases";
  if (!isTauriRuntime()) {
    window.open(target, "_blank", "noopener");
    return;
  }
  return invoke<void>("open_releases_page", { url: url ?? null });
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  if (!isTauriRuntime()) {
    return {
      status: "up_to_date",
      currentVersion: APP_VERSION,
      installKind: "portable",
      update: null,
      message: null,
    };
  }
  return invoke<UpdateCheckResult>("check_for_updates");
}

export async function installUpdate(update: AvailableUpdate): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("install_update", { update });
}

export async function setAutoCheckUpdates(enabled: boolean): Promise<boolean> {
  if (!isTauriRuntime()) return enabled;
  return invoke<boolean>("set_auto_check_updates", { enabled });
}

export async function listenUpdateProgress(
  onProgress: (progress: UpdateProgress) => void
): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlisten = await listen<UpdateProgress>("update-progress", (event) => {
    onProgress(event.payload);
  });
  return unlisten;
}

export async function remountAddons(deadlockDir: string): Promise<AppBootstrap> {
  if (!isTauriRuntime()) return mockBootstrap();
  return invoke<AppBootstrap>("remount_addons", { deadlockDir });
}

export async function getDebugInfo(deadlockDir: string | null): Promise<string> {
  if (!isTauriRuntime()) {
    return "CustomLock+ (browser preview mode)";
  }
  return invoke<string>("get_debug_info", { deadlockDir });
}

export async function listenDeadlockEvents(handlers: {
  onStagedCommitted: (op: StagedOperation) => void;
  onStagedError: (err: string) => void;
  onExited: () => void;
}): Promise<() => void> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  const unlisteners: UnlistenFn[] = [];
  unlisteners.push(
    await listen<StagedOperation>("deadlock-staged-committed", (event) => {
      handlers.onStagedCommitted(event.payload);
    })
  );
  unlisteners.push(
    await listen<string>("deadlock-staged-error", (event) => {
      handlers.onStagedError(event.payload);
    })
  );
  unlisteners.push(
    await listen("deadlock-exited", () => {
      handlers.onExited();
    })
  );
  return () => {
    for (const unlisten of unlisteners) {
      unlisten();
    }
  };
}

export async function reviewChanges(
  deadlockDir: string,
  config: ModConfig
): Promise<ReviewPlan> {
  if (!isTauriRuntime()) {
    const enabled = Object.entries(config).filter(([, v]) => v.enabled);
    return {
      targetVpkName: "pak01_dir.vpk",
      willMountAddons: false,
      totalFiles: enabled.length * 12,
      mods: enabled.map(([k]) => ({
        modId: k,
        label: k,
        fileCount: 12,
        paths: [],
      })),
      conflicts: [],
      deadlockRunning: false,
    };
  }
  return invoke<ReviewPlan>("review_changes", { deadlockDir, config });
}

export async function applyMods(
  deadlockDir: string,
  config: ModConfig
): Promise<ApplyResult> {
  if (!isTauriRuntime()) {
    return {
      vpkName: "pak01_dir.vpk",
      filesWritten: 24,
      gameinfoUpdated: false,
      history: [],
      conflicts: [],
      installedConfig: config,
      staged: false,
      stagedOperation: null,
    };
  }
  return invoke<ApplyResult>("apply_mods", { deadlockDir, config });
}

export async function removeAllMods(deadlockDir: string): Promise<ApplyResult> {
  if (!isTauriRuntime()) {
    return {
      vpkName: null,
      filesWritten: 0,
      gameinfoUpdated: false,
      history: [],
      conflicts: [],
      installedConfig: DEFAULT_CONFIG,
      staged: false,
      stagedOperation: null,
    };
  }
  return invoke<ApplyResult>("remove_all_mods", { deadlockDir });
}

export async function exportVpk(
  deadlockDir: string,
  config: ModConfig,
  modId: string | null,
  destinationPath: string
): Promise<number> {
  if (!isTauriRuntime()) return 12;
  return invoke<number>("export_vpk", {
    deadlockDir,
    config,
    modId,
    destinationPath,
  });
}

export async function prioritizeCustomLock(
  deadlockDir: string
): Promise<AppBootstrap> {
  if (!isTauriRuntime()) return mockBootstrap();
  return invoke<AppBootstrap>("prioritize_customlock", { deadlockDir });
}

export async function resolveConflict(
  deadlockDir: string,
  vpkName: string
): Promise<AppBootstrap> {
  if (!isTauriRuntime()) return mockBootstrap();
  return invoke<AppBootstrap>("resolve_conflict", { deadlockDir, vpkName });
}

export async function restoreDisabledMod(
  deadlockDir: string,
  vpkName: string
): Promise<AppBootstrap> {
  if (!isTauriRuntime()) return mockBootstrap();
  return invoke<AppBootstrap>("restore_disabled_mod", { deadlockDir, vpkName });
}

export async function restoreHistoryEntry(
  deadlockDir: string,
  snapshotId: string
): Promise<AppBootstrap> {
  if (!isTauriRuntime()) return mockBootstrap();
  return invoke<AppBootstrap>("restore_history_entry", {
    deadlockDir,
    snapshotId,
  });
}

export async function previewSound(
  category: string,
  presetId: string,
  isHeadshot?: boolean,
  customPath?: string | null
): Promise<SoundPreview | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<SoundPreview>("preview_sound", {
    category,
    presetId,
    isHeadshot: isHeadshot ?? false,
    customPath: customPath ?? null,
  });
}

export async function getSoundWaveform(
  category: string,
  presetId: string,
  isHeadshot?: boolean,
  customPath?: string | null
): Promise<SoundWaveform> {
  if (!isTauriRuntime()) {
    // Deterministic preview envelope for Vite browser dev mode
    let hash = 2166136261;
    const key = `${category}:${presetId}:${isHeadshot ? "h" : "b"}:${customPath ?? ""}`;
    for (let i = 0; i < key.length; i++) {
      hash ^= key.charCodeAt(i);
      hash = Math.imul(hash, 16777619);
    }
    const peaks: number[] = [];
    for (let i = 0; i < 64; i++) {
      const t = i / 63;
      const attack = Math.min(1, t * 14);
      const decay = Math.exp(-t * (isHeadshot ? 3.2 : 5.4));
      hash = (Math.imul(hash, 1664525) + 1013904223) >>> 0;
      const jitter = 0.65 + ((hash & 255) / 255) * 0.35;
      peaks.push(Math.min(1, attack * decay * jitter));
    }
    return { peaks, durationMs: isHeadshot ? 240 : 120 };
  }
  return invoke<SoundWaveform>("get_sound_waveform", {
    category,
    presetId,
    isHeadshot: isHeadshot ?? false,
    customPath: customPath ?? null,
  });
}

export async function pickDeadlockFolder(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await open({
    directory: true,
    multiple: false,
    title: "Select your Deadlock Steam folder",
  });
  return typeof res === "string" ? res : null;
}

export async function pickCustomAudioFile(): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await open({
    directory: false,
    multiple: false,
    title: "Choose a custom audio file",
    filters: [{ name: "Audio", extensions: ["wav", "mp3", "ogg", "flac"] }],
  });
  return typeof res === "string" ? res : null;
}

export async function pickExportVpkPath(defaultName: string): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const res = await save({
    title: "Export standalone VPK",
    defaultPath: defaultName,
    filters: [{ name: "Valve VPK", extensions: ["vpk"] }],
  });
  return typeof res === "string" ? res : null;
}

function mockPreviewAssets(): PreviewAssets {
  return {
    heroEnemyPng: null,
    heroAllyPng: null,
    heroVindictaPng: null,
    heroHazePng: null,
    backdropPng: null,
    scopeOverlayPng: null,
    galaxySkyPng: "",
    mapSurfaces: [
      { category: "Brick", name: "midtown red brick", hex: "#6B4539" },
      { category: "Asphalt", name: "road wet asphalt", hex: "#383635" },
      { category: "Concrete", name: "sidewalk trim", hex: "#76716A" },
      { category: "Stone", name: "limestone arch", hex: "#8B8275" },
      { category: "Wood", name: "crate plank", hex: "#6D543E" },
      { category: "Marble", name: "patron hall", hex: "#9E978B" },
      { category: "Roof", name: "copper patina", hex: "#4D645B" },
      { category: "Tile", name: "subway ceramic", hex: "#5A5D57" },
    ],
    totalMapSurfaces: 942,
    totalHeroTextures: 214,
  };
}

function mockBootstrap(): AppBootstrap {
  return {
    deadlockDir: "C:\\Program Files (x86)\\Steam\\steamapps\\common\\Deadlock",
    validInstall: true,
    addonsMounted: true,
    managedVpkName: "pak01_dir.vpk",
    deadlockRunning: false,
    stagedOperation: null,
    autoCheckUpdates: true,
    installKind: "portable",
    installedConfig: {
      ...DEFAULT_CONFIG,
      heroColor: { enabled: true, hex: "#FFFF00", brightness: 100, finish: "original" },
      enemyHealthBar: { enabled: true, hex: "#00F5FF", brightness: 100 },
      soulOrbs: {
        enabled: true,
        mode: "single",
        hex: "#FF00FF",
        brightness: 100,
        enemyHex: "#FF5533",
        enemyBrightness: 100,
      },
      outlines: {
        enabled: true,
        enemyHex: "#FFFF00",
        enemyBrightness: 100,
        allyHex: "#00FFFF",
        allyBrightness: 100,
      },
      galaxySky: { enabled: true },
      vindictaScope: { enabled: true },
      hitSounds: {
        enabled: true,
        mode: "combo",
        comboId: "pixel",
        bodyId: "pixel",
        headId: "pixel",
        customBodyPath: null,
        customHeadPath: null,
      },
    },
    conflicts: [],
    disabledMods: [],
    history: [
      {
        id: "20261220_004500_000",
        timestamp: "Dec 20, 12:45 AM",
        action: "Apply",
        summary: "Applied 8 mods (Hero color, Soul orbs, Outlines, Galaxy sky...)",
        hadVpk: true,
        vpkName: "pak01_dir.vpk",
        disabledVpksMoved: [],
      },
    ],
    hitCombos: [
      { id: "ceramic", name: "Ceramic", bodyDesc: "Bright porcelain tap", headDesc: "Shimmering glass chime" },
      { id: "vinyl", name: "Vinyl", bodyDesc: "Quick pitch-chirp scratch", headDesc: "Crisp resonant vocal ping" },
      { id: "chiptune", name: "8-Bit", bodyDesc: "Tight retro square blip", headDesc: "Rising 8-bit triad jingle" },
      { id: "fracture", name: "Fracture", bodyDesc: "Sharp metal plate tick", headDesc: "Brittle snap and crack" },
      { id: "tuc", name: "Classic Tuc", bodyDesc: "Short dry percussive tuc", headDesc: "Crisper overtone tuc" },
      { id: "marble", name: "Marble", bodyDesc: "Glassy marble click", headDesc: "Double rising bounce" },
      { id: "cork", name: "Cork", bodyDesc: "Soft hollow knock", headDesc: "Rising cork pop" },
      { id: "bamboo", name: "Bamboo", bodyDesc: "Low wooden clack", headDesc: "Twin hollow bamboo taps" },
      { id: "spring", name: "Spring", bodyDesc: "Deep droplet plop", headDesc: "Elastic rising spring" },
      { id: "pixel", name: "Pixel", bodyDesc: "Light ping-pong tap", headDesc: "Three rising synth notes" },
      { id: "arcade", name: "Arcade", bodyDesc: "Low digital pulse", headDesc: "Three-step arcade burst" },
      { id: "bubble", name: "Bubble", bodyDesc: "Warm water drop", headDesc: "Three quick bubble pops" },
      { id: "crystal", name: "Crystal", bodyDesc: "Pure FM bell ping", headDesc: "Harmonic dual chime" },
    ],
    levelUpPresets: [
      { id: "checkpoint", name: "Checkpoint", description: "Warm two-note brass chord" },
      { id: "arcane", name: "Arcane Chime", description: "Bright ascending fifth shimmer" },
      { id: "octave", name: "Octave Lift", description: "Clean bell octave rise" },
      { id: "crystal_bloom", name: "Crystal Bloom", description: "Sparkling harmonic triad" },
      { id: "pixel_up", name: "Pixel Chime", description: "Classic 4-note retro arpeggio" },
    ],
    wallJumpPresets: [
      { id: "bubblegum", name: "Bubble Pop", description: "Elastic hollow pop" },
      { id: "air_snap", name: "Air Snap", description: "Crisp aerodynamic whoosh snap" },
      { id: "spring_coil", name: "Spring Coil", description: "Bouncy upward pitch sweep" },
    ],
    woodenCratesPresets: [
      { id: "clean_snap", name: "Clean Snap", description: "Tight dry splinter pop" },
      { id: "coin_chime", name: "Coin Chime", description: "Bright loot pickup chime" },
    ],
    heavyCratesPresets: [
      { id: "anvil", name: "Anvil Thud", description: "Heavy metallic strike + sub" },
      { id: "brass_gong", name: "Brass Gong", description: "Deep resonant brass swell" },
    ],
    goldenStatuesPresets: [
      { id: "golden_chime", name: "Golden Chime", description: "Rich shimmering gold triad" },
      { id: "treasure", name: "Treasure Shimmer", description: "Ascending metallic sparkle" },
    ],
  };
}
