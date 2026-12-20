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
  style: "clean" | "thick" | "extra_thick";
  width?: number;
  enemyHex: string;
  enemyBrightness: number;
  allyHex: string;
  allyBrightness: number;
}

export function getOutlineWidth(outlines: OutlinesSetting): number {
  if (typeof outlines.width === "number" && Number.isFinite(outlines.width)) {
    return Math.max(1.5, Math.min(14, outlines.width));
  }
  if (outlines.style === "extra_thick") return 11;
  if (outlines.style === "thick") return 7;
  return 2.5;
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
    style: "clean",
    width: 2.5,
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
  { id: "outlines", label: "Outlines", group: "visuals", summary: "Set enemy and ally outline colors and thickness from clean to extra thick." },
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
