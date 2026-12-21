export const APP_VERSION = "1.0.1";

export type ModId =
  | "heroColor"
  | "soulOrbs"
  | "outlines"
  | "mapTextures"
  | "galaxySky"
  | "enemyHealthBar"
  | "allyHealthBar"
  | "vindictaScope"
  | "hitSounds"
  | "levelUpSound"
  | "wallJumpSound"
  | "woodenCratesSound"
  | "heavyCratesSound"
  | "goldenStatuesSound";

export interface ColorSetting {
  enabled: boolean;
  hex: string;
  brightness: number;
}

export interface HeroColorSetting {
  enabled: boolean;
  hex: string;
  brightness: number;
  finish: "original" | "matte";
}

export interface SoulOrbsSetting {
  enabled: boolean;
  mode: "single" | "per_team";
  hex: string;
  brightness: number;
  enemyHex: string;
  enemyBrightness: number;
}

export interface OutlinesSetting {
  enabled: boolean;
  enemyHex: string;
  enemyBrightness: number;
  allyHex: string;
  allyBrightness: number;
}

export interface HitSoundsSetting {
  enabled: boolean;
  mode: "combo" | "separate";
  comboId: string;
  bodyId: string;
  headId: string;
  customBodyPath: string | null;
  customHeadPath: string | null;
}

export interface CategorySoundSetting {
  enabled: boolean;
  presetId: string;
  customPath: string | null;
}

export interface ToggleSetting {
  enabled: boolean;
}

export interface ModConfig {
  heroColor: HeroColorSetting;
  enemyHealthBar: ColorSetting;
  allyHealthBar: ColorSetting;
  soulOrbs: SoulOrbsSetting;
  outlines: OutlinesSetting;
  mapTextures: ToggleSetting;
  galaxySky: ToggleSetting;
  vindictaScope: ToggleSetting;
  hitSounds: HitSoundsSetting;
  levelUpSound: CategorySoundSetting;
  wallJumpSound: CategorySoundSetting;
  woodenCratesSound: CategorySoundSetting;
  heavyCratesSound: CategorySoundSetting;
  goldenStatuesSound: CategorySoundSetting;
}

export interface ConflictEntry {
  vpkName: string;
  modId: string;
  modLabel: string;
  overlapCount: number;
  loadsBeforeOurs: boolean;
}

export interface DisabledModInfo {
  vpkName: string;
  sizeBytes: number;
}

export interface HistoryEntry {
  id: string;
  timestamp: string;
  action: string;
  summary: string;
  hadVpk: boolean;
  vpkName: string | null;
  disabledVpksMoved: string[];
}

export interface HitComboInfo {
  id: string;
  name: string;
  bodyDesc: string;
  headDesc: string;
}

export interface SoundPresetInfo {
  id: string;
  name: string;
  description: string;
}

export interface StagedOperation {
  action: "apply" | "remove" | string;
  targetVpkName: string;
  filesWritten: number;
  stagedPath: string;
  summary: string;
}

export interface MapSurfaceSample {
  category: string;
  name: string;
  hex: string;
}

export interface PreviewAssets {
  heroEnemyPng: string | null;
  heroAllyPng: string | null;
  heroVindictaPng: string | null;
  heroHazePng: string | null;
  backdropPng: string | null;
  scopeOverlayPng: string | null;
  galaxySkyPng: string;
  mapSurfaces: MapSurfaceSample[];
  totalMapSurfaces: number;
  totalHeroTextures: number;
}

export interface DeadlockStatus {
  running: boolean;
  staged: StagedOperation | null;
  committedSummary: string | null;
  addonsMounted?: boolean | null;
}

export interface SoundPreview {
  wavBase64: string;
  peaks: number[];
  durationMs: number;
}

export interface SoundWaveform {
  peaks: number[];
  durationMs: number;
}

export type InstallKind = "nsisInstaller" | "portable";

export interface ReleaseHighlight {
  title: string;
  before: string | null;
  after: string | null;
}

export interface AvailableUpdate {
  version: string;
  tagName: string;
  notesUrl: string;
  assetName: string | null;
  downloadUrl: string | null;
  expectedSha256: string | null;
  sizeBytes: number;
  installKind: InstallKind;
  canInstall: boolean;
  highlights: ReleaseHighlight[];
}

export interface UpdateCheckResult {
  status: "available" | "up_to_date" | "error";
  currentVersion: string;
  installKind: InstallKind;
  update: AvailableUpdate | null;
  message: string | null;
}

export interface UpdateProgress {
  phase: "downloading" | "verifying" | "installing" | string;
  percent: number;
  message: string;
}

export interface AppBootstrap {
  deadlockDir: string | null;
  validInstall: boolean;
  addonsMounted: boolean;
  managedVpkName: string | null;
  installedConfig: ModConfig;
  conflicts: ConflictEntry[];
  disabledMods: DisabledModInfo[];
  history: HistoryEntry[];
  hitCombos: HitComboInfo[];
  levelUpPresets: SoundPresetInfo[];
  wallJumpPresets: SoundPresetInfo[];
  woodenCratesPresets: SoundPresetInfo[];
  heavyCratesPresets: SoundPresetInfo[];
  goldenStatuesPresets: SoundPresetInfo[];
  deadlockRunning: boolean;
  stagedOperation: StagedOperation | null;
  autoCheckUpdates: boolean;
  installKind: InstallKind;
}

export interface ModFileSummary {
  modId: string;
  label: string;
  fileCount: number;
  paths: string[];
}

export interface ReviewPlan {
  targetVpkName: string;
  willMountAddons: boolean;
  totalFiles: number;
  mods: ModFileSummary[];
  conflicts: ConflictEntry[];
  deadlockRunning: boolean;
}

export interface ApplyResult {
  vpkName: string | null;
  filesWritten: number;
  gameinfoUpdated: boolean;
  history: HistoryEntry[];
  conflicts: ConflictEntry[];
  installedConfig: ModConfig;
  staged: boolean;
  stagedOperation: StagedOperation | null;
}

export const DEFAULT_CONFIG: ModConfig = {
  heroColor: { enabled: false, hex: "#FFFF00", brightness: 100, finish: "original" },
  enemyHealthBar: { enabled: false, hex: "#00F5FF", brightness: 100 },
  allyHealthBar: { enabled: false, hex: "#F5E8C7", brightness: 100 },
  soulOrbs: {
    enabled: false,
    mode: "single",
    hex: "#FF00FF",
    brightness: 100,
    enemyHex: "#FF5533",
    enemyBrightness: 100,
  },
  outlines: {
    enabled: false,
    enemyHex: "#FFFF00",
    enemyBrightness: 100,
    allyHex: "#00FFFF",
    allyBrightness: 100,
  },
  mapTextures: { enabled: false },
  galaxySky: { enabled: false },
  vindictaScope: { enabled: false },
  hitSounds: {
    enabled: false,
    mode: "combo",
    comboId: "pixel",
    bodyId: "pixel",
    headId: "pixel",
    customBodyPath: null,
    customHeadPath: null,
  },
  levelUpSound: { enabled: false, presetId: "checkpoint", customPath: null },
  wallJumpSound: { enabled: false, presetId: "bubblegum", customPath: null },
  woodenCratesSound: { enabled: false, presetId: "clean_snap", customPath: null },
  heavyCratesSound: { enabled: false, presetId: "anvil", customPath: null },
  goldenStatuesSound: { enabled: false, presetId: "golden_chime", customPath: null },
};

export interface ModMeta {
  id: ModId;
  label: string;
  group: "visuals" | "hud" | "audio";
  summary: string;
}

export const MOD_CATALOG: ModMeta[] = [
  { id: "heroColor", label: "Hero color", group: "visuals", summary: "Recolor every playable hero with an original or matte finish." },
  { id: "soulOrbs", label: "Soul orbs", group: "visuals", summary: "Pick one color for all orbs or separate colors for each team." },
  { id: "outlines", label: "Outlines", group: "visuals", summary: "Set bright custom colors for enemy and ally hero outlines." },
  { id: "mapTextures", label: "Map textures", group: "visuals", summary: "Flatten Midtown surfaces into clean, Quake-style architecture tones." },
  { id: "galaxySky", label: "Galaxy sky", group: "visuals", summary: "Replace dusk and winter skies with a starry nebula backdrop." },
  { id: "enemyHealthBar", label: "Enemy health bar", group: "hud", summary: "Choose the overhead health bar color for enemy heroes and units." },
  { id: "allyHealthBar", label: "Ally health bar", group: "hud", summary: "Choose the overhead health bar color for teammates." },
  { id: "vindictaScope", label: "Vindicta scope", group: "hud", summary: "Hide the black scope border while keeping your reticle and zoom." },
  { id: "hitSounds", label: "Hit sounds", group: "audio", summary: "Replace body shot and headshot confirmations, or drop in your own audio." },
  { id: "levelUpSound", label: "Ability point", group: "audio", summary: "Replaces the sound when you unlock an ability point (AP)." },
  { id: "wallJumpSound", label: "Wall jump", group: "audio", summary: "Plays whenever you push off a wall." },
  { id: "woodenCratesSound", label: "Wooden crates", group: "audio", summary: "Plays when breaking wooden crates and holiday gifts." },
  { id: "heavyCratesSound", label: "Heavy crates", group: "audio", summary: "Plays when a charged melee breaks a heavy crate." },
  { id: "goldenStatuesSound", label: "Golden statues", group: "audio", summary: "Plays when you shatter a golden statue." },
];

export interface StarterPreset {
  id: string;
  name: string;
  description: string;
  config: ModConfig;
}

export const STARTER_PRESETS: StarterPreset[] = [
  {
    id: "high_vis_comp",
    name: "High-Vis Comp",
    description: "Matte yellow heroes, cyan enemy bar, per-team orbs, bright outlines, clean scope, Pixel hits.",
    config: {
      ...DEFAULT_CONFIG,
      heroColor: { enabled: true, hex: "#FFFF00", brightness: 100, finish: "matte" },
      enemyHealthBar: { enabled: true, hex: "#00F5FF", brightness: 100 },
      soulOrbs: {
        enabled: true,
        mode: "per_team",
        hex: "#00FFAA",
        brightness: 100,
        enemyHex: "#FF3B30",
        enemyBrightness: 110,
      },
      outlines: {
        enabled: true,
        enemyHex: "#FFFF00",
        enemyBrightness: 110,
        allyHex: "#00FFFF",
        allyBrightness: 100,
      },
      vindictaScope: { enabled: true },
      hitSounds: { ...DEFAULT_CONFIG.hitSounds, enabled: true, mode: "combo", comboId: "pixel" },
    },
  },
  {
    id: "max_fps_clean",
    name: "Max FPS Clean",
    description: "Flat Midtown textures, clean scope, crisp enemy health bar, and bright enemy outlines.",
    config: {
      ...DEFAULT_CONFIG,
      mapTextures: { enabled: true },
      enemyHealthBar: { enabled: true, hex: "#00F5FF", brightness: 100 },
      outlines: {
        enabled: true,
        enemyHex: "#FFFF00",
        enemyBrightness: 100,
        allyHex: "#00FFFF",
        allyBrightness: 100,
      },
      vindictaScope: { enabled: true },
    },
  },
  {
    id: "audio_only",
    name: "Audio Only",
    description: "Original visuals with crisp custom hit sounds and gameplay audio cues.",
    config: {
      ...DEFAULT_CONFIG,
      hitSounds: { ...DEFAULT_CONFIG.hitSounds, enabled: true, mode: "combo", comboId: "pixel" },
      levelUpSound: { ...DEFAULT_CONFIG.levelUpSound, enabled: true, presetId: "checkpoint" },
      wallJumpSound: { ...DEFAULT_CONFIG.wallJumpSound, enabled: true, presetId: "bubblegum" },
      woodenCratesSound: { ...DEFAULT_CONFIG.woodenCratesSound, enabled: true, presetId: "clean_snap" },
      heavyCratesSound: { ...DEFAULT_CONFIG.heavyCratesSound, enabled: true, presetId: "anvil" },
      goldenStatuesSound: { ...DEFAULT_CONFIG.goldenStatuesSound, enabled: true, presetId: "golden_chime" },
    },
  },
];

/** Strip local filesystem paths before sharing a profile or loadout code with friends. */
export function sanitizeConfigForShare(cfg: ModConfig): ModConfig {
  const copy = structuredClone(cfg);
  copy.hitSounds.customBodyPath = null;
  copy.hitSounds.customHeadPath = null;
  copy.levelUpSound.customPath = null;
  copy.wallJumpSound.customPath = null;
  copy.woodenCratesSound.customPath = null;
  copy.heavyCratesSound.customPath = null;
  copy.goldenStatuesSound.customPath = null;
  return copy;
}

/** Merge a partial/older imported ModConfig cleanly over DEFAULT_CONFIG. */
export function normalizeImportedConfig(raw: unknown): ModConfig | null {
  if (!raw || typeof raw !== "object") return null;
  const src = raw as Partial<ModConfig>;
  if (!src.heroColor || !src.hitSounds) return null;
  return {
    heroColor: { ...DEFAULT_CONFIG.heroColor, ...src.heroColor },
    enemyHealthBar: { ...DEFAULT_CONFIG.enemyHealthBar, ...src.enemyHealthBar },
    allyHealthBar: { ...DEFAULT_CONFIG.allyHealthBar, ...src.allyHealthBar },
    soulOrbs: { ...DEFAULT_CONFIG.soulOrbs, ...src.soulOrbs },
    outlines: {
      enabled: Boolean(src.outlines?.enabled),
      enemyHex: src.outlines?.enemyHex ?? DEFAULT_CONFIG.outlines.enemyHex,
      enemyBrightness: src.outlines?.enemyBrightness ?? DEFAULT_CONFIG.outlines.enemyBrightness,
      allyHex: src.outlines?.allyHex ?? DEFAULT_CONFIG.outlines.allyHex,
      allyBrightness: src.outlines?.allyBrightness ?? DEFAULT_CONFIG.outlines.allyBrightness,
    },
    mapTextures: { ...DEFAULT_CONFIG.mapTextures, ...src.mapTextures },
    galaxySky: { ...DEFAULT_CONFIG.galaxySky, ...src.galaxySky },
    vindictaScope: { ...DEFAULT_CONFIG.vindictaScope, ...src.vindictaScope },
    hitSounds: { ...DEFAULT_CONFIG.hitSounds, ...src.hitSounds },
    levelUpSound: { ...DEFAULT_CONFIG.levelUpSound, ...src.levelUpSound },
    wallJumpSound: { ...DEFAULT_CONFIG.wallJumpSound, ...src.wallJumpSound },
    woodenCratesSound: { ...DEFAULT_CONFIG.woodenCratesSound, ...src.woodenCratesSound },
    heavyCratesSound: { ...DEFAULT_CONFIG.heavyCratesSound, ...src.heavyCratesSound },
    goldenStatuesSound: { ...DEFAULT_CONFIG.goldenStatuesSound, ...src.goldenStatuesSound },
  };
}

export function encodeShareCode(cfg: ModConfig): string {
  const json = JSON.stringify(sanitizeConfigForShare(cfg));
  const bytes = new TextEncoder().encode(json);
  let bin = "";
  for (let i = 0; i < bytes.length; i += 1) {
    bin += String.fromCharCode(bytes[i]);
  }
  const b64 = btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
  return `CLP1:${b64}`;
}

export function decodeShareCode(input: string): ModConfig | null {
  const trimmed = input.trim();
  if (!trimmed) return null;
  try {
    if (trimmed.startsWith("{")) {
      return normalizeImportedConfig(JSON.parse(trimmed));
    }
    const payload = trimmed.startsWith("CLP1:") ? trimmed.slice(5).trim() : trimmed;
    const std = payload.replace(/-/g, "+").replace(/_/g, "/");
    const padded = std + "=".repeat((4 - (std.length % 4)) % 4);
    const bin = atob(padded);
    const bytes = new Uint8Array(bin.length);
    for (let i = 0; i < bin.length; i += 1) {
      bytes[i] = bin.charCodeAt(i);
    }
    const json = new TextDecoder().decode(bytes);
    return normalizeImportedConfig(JSON.parse(json));
  } catch {
    return null;
  }
}
