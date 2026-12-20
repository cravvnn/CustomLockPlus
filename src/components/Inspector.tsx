import React, { useState } from "react";
import { Download, FolderOpen, Play, RotateCcw } from "lucide-react";
import {
  AppBootstrap,
  CategorySoundSetting,
  getOutlineWidth,
  MOD_CATALOG,
  ModConfig,
  ModId,
  PreviewAssets,
  SoundPresetInfo,
} from "../state/types";
import { ColorEditor } from "./ColorWheel";
import { LiveStage } from "./LiveStage";

interface InspectorProps {
  selectedMod: ModId;
  config: ModConfig;
  bootstrap: AppBootstrap;
  previewAssets: PreviewAssets | null;
  previewLoading: boolean;
  onUpdate: (updater: (prev: ModConfig) => ModConfig) => void;
  onToggle: (id: ModId) => void;
  onExportSingle: (id: ModId) => void;
  onPlaySound: (
    category: string,
    presetId: string,
    isHeadshot?: boolean,
    customPath?: string | null
  ) => void;
  onPickAudio: (onPicked: (path: string) => void) => void;
}

export const Inspector: React.FC<InspectorProps> = ({
  selectedMod,
  config,
  bootstrap,
  previewAssets,
  previewLoading,
  onUpdate,
  onToggle,
  onExportSingle,
  onPlaySound,
  onPickAudio,
}) => {
  const [subTarget, setSubTarget] = useState<"primary" | "secondary">("primary");
  const [pulseKey, setPulseKey] = useState(0);
  const [lastPlayedChannel, setLastPlayedChannel] = useState<
    "body" | "head" | "single"
  >("single");
  const meta = MOD_CATALOG.find((m) => m.id === selectedMod)!;
  const enabled = config[selectedMod].enabled;

  const triggerPlay = (
    category: string,
    presetId: string,
    isHeadshot?: boolean,
    customPath?: string | null
  ) => {
    setLastPlayedChannel(
      category === "hit_sounds" ? (isHeadshot ? "head" : "body") : "single"
    );
    setPulseKey((k) => k + 1);
    onPlaySound(category, presetId, isHeadshot, customPath);
  };

  const renderCategorySound = (
    catKey: "level_up" | "wall_jump" | "wooden_crates" | "heavy_crates" | "golden_statues",
    field:
      | "levelUpSound"
      | "wallJumpSound"
      | "woodenCratesSound"
      | "heavyCratesSound"
      | "goldenStatuesSound",
    presets: SoundPresetInfo[]
  ) => {
    const setting: CategorySoundSetting = config[field];
    const current = presets.find((p) => p.id === setting.presetId);

    return (
      <div className="control-section">
        <div className="control-row">
          <div>
            <div className="control-label">Built-in sound</div>
            <div className="control-hint">
              {current?.description ?? "Select a preset and press Play to preview."}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <select
              className="select-input"
              aria-label={`${meta.label} sound preset`}
              value={setting.presetId}
              onChange={(e) => {
                const v = e.target.value;
                onUpdate((prev) => ({
                  ...prev,
                  [field]: { ...prev[field], presetId: v, customPath: null },
                }));
              }}
            >
              {presets.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                </option>
              ))}
            </select>
            <button
              type="button"
              className="btn"
              onClick={() =>
                triggerPlay(catKey, setting.presetId, false, setting.customPath)
              }
            >
              <Play size={14} strokeWidth={2} aria-hidden="true" />
              <span>Play</span>
            </button>
          </div>
        </div>

        <div className="custom-file-row">
          <div>
            <div className="control-label">Custom audio file</div>
            <div className="control-hint mono">
              {setting.customPath
                ? setting.customPath
                : "Optional: use any .wav, .mp3, .ogg, or .flac file"}
            </div>
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            {setting.customPath && (
              <button
                type="button"
                className="icon-btn"
                onClick={() =>
                  onUpdate((prev) => ({
                    ...prev,
                    [field]: { ...prev[field], customPath: null },
                  }))
                }
              >
                <RotateCcw size={14} aria-hidden="true" />
                <span>Use preset</span>
              </button>
            )}
            <button
              type="button"
              className="icon-btn"
              onClick={() =>
                onPickAudio((path) =>
                  onUpdate((prev) => ({
                    ...prev,
                    [field]: { ...prev[field], customPath: path },
                  }))
                )
              }
            >
              <FolderOpen size={14} aria-hidden="true" />
              <span>Choose file</span>
            </button>
          </div>
        </div>
      </div>
    );
  };

  return (
    <main className="inspector-pane">
      <div className="inspector-header">
        <div>
          <h1 className="inspector-title">{meta.label}</h1>
          <p className="inspector-desc">{meta.summary}</p>
        </div>

        <div className="inspector-header-actions">
          <button
            type="button"
            className="icon-btn"
            onClick={() => onExportSingle(selectedMod)}
            title="Export this mod as a standalone VPK file"
          >
            <Download size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>Export VPK</span>
          </button>

          <label className="enable-toggle-wrap">
            <span>{enabled ? "On" : "Off"}</span>
            <button
              type="button"
              role="switch"
              aria-checked={enabled}
              aria-label={`Enable ${meta.label}`}
              className="switch"
              onClick={() => onToggle(selectedMod)}
            />
          </label>
        </div>
      </div>

      <LiveStage
        config={config}
        selectedMod={selectedMod}
        previewAssets={previewAssets}
        previewLoading={previewLoading}
        pulseKey={pulseKey}
        lastPlayedChannel={lastPlayedChannel}
      />

      {/* Per-mod controls */}
      {selectedMod === "heroColor" && (
        <div className="control-section">
          <div className="control-row">
            <div>
              <div className="control-label">Surface finish</div>
              <div className="control-hint">
                {config.heroColor.finish === "original"
                  ? "Keeps metal shine and darker reflective armor."
                  : "Flattens metal and roughness for a uniform bright matte look."}
              </div>
            </div>
            <div className="segmented" role="group" aria-label="Hero color finish">
              <button
                type="button"
                aria-pressed={config.heroColor.finish === "original"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    heroColor: { ...p.heroColor, finish: "original" },
                  }))
                }
              >
                Original
              </button>
              <button
                type="button"
                aria-pressed={config.heroColor.finish === "matte"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    heroColor: { ...p.heroColor, finish: "matte" },
                  }))
                }
              >
                Matte
              </button>
            </div>
          </div>

          <ColorEditor
            hex={config.heroColor.hex}
            brightness={config.heroColor.brightness}
            onChange={(hex, brightness) =>
              onUpdate((p) => ({
                ...p,
                heroColor: { ...p.heroColor, hex, brightness },
              }))
            }
          />
        </div>
      )}

      {selectedMod === "enemyHealthBar" && (
        <ColorEditor
          hex={config.enemyHealthBar.hex}
          brightness={config.enemyHealthBar.brightness}
          onChange={(hex, brightness) =>
            onUpdate((p) => ({
              ...p,
              enemyHealthBar: { ...p.enemyHealthBar, hex, brightness },
            }))
          }
        />
      )}

      {selectedMod === "allyHealthBar" && (
        <ColorEditor
          hex={config.allyHealthBar.hex}
          brightness={config.allyHealthBar.brightness}
          onChange={(hex, brightness) =>
            onUpdate((p) => ({
              ...p,
              allyHealthBar: { ...p.allyHealthBar, hex, brightness },
            }))
          }
        />
      )}

      {selectedMod === "soulOrbs" && (
        <div className="control-section">
          <div className="control-row">
            <div>
              <div className="control-label">Color mode</div>
              <div className="control-hint">
                Use one color for every orb, or pick separate colors for secure and deny orbs.
              </div>
            </div>
            <div className="segmented" role="group" aria-label="Soul orb color mode">
              <button
                type="button"
                aria-pressed={config.soulOrbs.mode === "single"}
                onClick={() => {
                  setSubTarget("primary");
                  onUpdate((p) => ({
                    ...p,
                    soulOrbs: { ...p.soulOrbs, mode: "single" },
                  }));
                }}
              >
                One color
              </button>
              <button
                type="button"
                aria-pressed={config.soulOrbs.mode === "per_team"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    soulOrbs: { ...p.soulOrbs, mode: "per_team" },
                  }))
                }
              >
                Per team
              </button>
            </div>
          </div>

          {config.soulOrbs.mode === "per_team" && (
            <div className="control-row">
              <span className="control-label">Editing</span>
              <div className="segmented" role="group" aria-label="Team orb target">
                <button
                  type="button"
                  aria-pressed={subTarget === "primary"}
                  onClick={() => setSubTarget("primary")}
                >
                  Ally / Secure orbs
                </button>
                <button
                  type="button"
                  aria-pressed={subTarget === "secondary"}
                  onClick={() => setSubTarget("secondary")}
                >
                  Enemy / Deny orbs
                </button>
              </div>
            </div>
          )}

          <ColorEditor
            hex={
              config.soulOrbs.mode === "per_team" && subTarget === "secondary"
                ? config.soulOrbs.enemyHex
                : config.soulOrbs.hex
            }
            brightness={
              config.soulOrbs.mode === "per_team" && subTarget === "secondary"
                ? config.soulOrbs.enemyBrightness
                : config.soulOrbs.brightness
            }
            onChange={(hex, brightness) =>
              onUpdate((p) => ({
                ...p,
                soulOrbs:
                  p.soulOrbs.mode === "per_team" && subTarget === "secondary"
                    ? { ...p.soulOrbs, enemyHex: hex, enemyBrightness: brightness }
                    : { ...p.soulOrbs, hex, brightness },
              }))
            }
          />
        </div>
      )}

      {selectedMod === "outlines" && (
        <div className="control-section">
          <div className="control-row">
            <div>
              <div className="control-label">Outline weight</div>
              <div className="control-hint">
                Shows on enemies and teammates; uses exterior non-fading thickness.
              </div>
            </div>
            <div className="segmented" role="group" aria-label="Outline style">
              <button
                type="button"
                aria-pressed={config.outlines.style === "clean"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    outlines: { ...p.outlines, style: "clean", width: 2.5 },
                  }))
                }
              >
                Clean
              </button>
              <button
                type="button"
                aria-pressed={config.outlines.style === "thick"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    outlines: { ...p.outlines, style: "thick", width: 7.0 },
                  }))
                }
              >
                Thick
              </button>
              <button
                type="button"
                aria-pressed={config.outlines.style === "extra_thick"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    outlines: { ...p.outlines, style: "extra_thick", width: 11.0 },
                  }))
                }
              >
                Extra thick
              </button>
            </div>
          </div>

          <div className="slider-row">
            <label className="slider-label" htmlFor="outline-width-slider">
              Thickness
            </label>
            <input
              id="outline-width-slider"
              type="range"
              min={2}
              max={14}
              step={0.5}
              value={getOutlineWidth(config.outlines)}
              onChange={(e) => {
                const w = Number(e.target.value);
                const nextStyle = w <= 4 ? "clean" : w <= 9 ? "thick" : "extra_thick";
                onUpdate((p) => ({
                  ...p,
                  outlines: { ...p.outlines, style: nextStyle, width: w },
                }));
              }}
            />
            <span className="slider-val">{getOutlineWidth(config.outlines).toFixed(1)}px</span>
          </div>

          <div className="control-row">
            <span className="control-label">Editing</span>
            <div className="segmented" role="group" aria-label="Outline team target">
              <button
                type="button"
                aria-pressed={subTarget === "primary"}
                onClick={() => setSubTarget("primary")}
              >
                Enemies ({config.outlines.enemyHex})
              </button>
              <button
                type="button"
                aria-pressed={subTarget === "secondary"}
                onClick={() => setSubTarget("secondary")}
              >
                Allies ({config.outlines.allyHex})
              </button>
            </div>
          </div>

          <ColorEditor
            hex={
              subTarget === "secondary"
                ? config.outlines.allyHex
                : config.outlines.enemyHex
            }
            brightness={
              subTarget === "secondary"
                ? config.outlines.allyBrightness
                : config.outlines.enemyBrightness
            }
            onChange={(hex, brightness) =>
              onUpdate((p) => ({
                ...p,
                outlines:
                  subTarget === "secondary"
                    ? { ...p.outlines, allyHex: hex, allyBrightness: brightness }
                    : { ...p.outlines, enemyHex: hex, enemyBrightness: brightness },
              }))
            }
          />
        </div>
      )}

      {(selectedMod === "mapTextures" ||
        selectedMod === "galaxySky" ||
        selectedMod === "vindictaScope") && (
        <div className="control-section">
          <div className="control-hint">
            {selectedMod === "mapTextures" &&
              "Flattens Midtown's world, building, and prop textures (color, normal, roughness, and displacement) into lightweight 4x4 reflectivity-matched surfaces for cleaner visibility and lower VRAM use."}
            {selectedMod === "galaxySky" &&
              "Builds a seamless 6-face starfield and purple-indigo nebula cubemap over Midtown's dusk, winter, and seasonal skies."}
            {selectedMod === "vindictaScope" &&
              "Removes the dark outer vignette and scope bars while keeping your crosshair, zoom magnification, and charge indicator."}
          </div>
        </div>
      )}

      {selectedMod === "hitSounds" && (
        <div className="control-section">
          <div className="control-row">
            <div>
              <div className="control-label">Selection mode</div>
              <div className="control-hint">
                Replaces Deadlock&apos;s body shot and headshot hit indicator audio across heroes, troopers, and objectives.
              </div>
            </div>
            <div className="segmented" role="group" aria-label="Hit sound mode">
              <button
                type="button"
                aria-pressed={config.hitSounds.mode === "combo"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    hitSounds: { ...p.hitSounds, mode: "combo" },
                  }))
                }
              >
                Combos (13)
              </button>
              <button
                type="button"
                aria-pressed={config.hitSounds.mode === "separate"}
                onClick={() =>
                  onUpdate((p) => ({
                    ...p,
                    hitSounds: { ...p.hitSounds, mode: "separate" },
                  }))
                }
              >
                Mix body &amp; headshot
              </button>
            </div>
          </div>

          {config.hitSounds.mode === "combo" ? (
            <div className="control-row">
              <div>
                <div className="control-label">Hit sound combo</div>
                <div className="control-hint">
                  {(() => {
                    const c = bootstrap.hitCombos.find(
                      (x) => x.id === config.hitSounds.comboId
                    );
                    return c ? `${c.bodyDesc} · ${c.headDesc}` : "";
                  })()}
                </div>
              </div>
              <select
                className="select-input"
                aria-label="Hit sound combo"
                value={config.hitSounds.comboId}
                onChange={(e) => {
                  const id = e.target.value;
                  onUpdate((p) => ({
                    ...p,
                    hitSounds: {
                      ...p.hitSounds,
                      comboId: id,
                      bodyId: id,
                      headId: id,
                      customBodyPath: null,
                      customHeadPath: null,
                    },
                  }));
                }}
              >
                {bootstrap.hitCombos.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.name}
                  </option>
                ))}
              </select>
            </div>
          ) : (
            <div className="sound-pad-grid">
              <div className="control-section">
                <span className="control-label">Body shot</span>
                <select
                  className="select-input"
                  aria-label="Body shot sound"
                  value={config.hitSounds.bodyId}
                  onChange={(e) =>
                    onUpdate((p) => ({
                      ...p,
                      hitSounds: {
                        ...p.hitSounds,
                        bodyId: e.target.value,
                        customBodyPath: null,
                      },
                    }))
                  }
                >
                  {bootstrap.hitCombos.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name} ({c.bodyDesc})
                    </option>
                  ))}
                </select>
              </div>
              <div className="control-section">
                <span className="control-label">Headshot</span>
                <select
                  className="select-input"
                  aria-label="Headshot sound"
                  value={config.hitSounds.headId}
                  onChange={(e) =>
                    onUpdate((p) => ({
                      ...p,
                      hitSounds: {
                        ...p.hitSounds,
                        headId: e.target.value,
                        customHeadPath: null,
                      },
                    }))
                  }
                >
                  {bootstrap.hitCombos.map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name} ({c.headDesc})
                    </option>
                  ))}
                </select>
              </div>
            </div>
          )}

          {/* Interactive preview pads */}
          <div className="sound-pad-grid">
            <button
              type="button"
              className="sound-trigger"
              onClick={() =>
                triggerPlay(
                  "hit_sounds",
                  config.hitSounds.mode === "combo"
                    ? config.hitSounds.comboId
                    : config.hitSounds.bodyId,
                  false,
                  config.hitSounds.customBodyPath
                )
              }
            >
              <div>
                <div className="control-label">Preview body shot</div>
                <div className="control-hint">
                  {config.hitSounds.customBodyPath ? "Custom audio" : "Plays on hit & DOT"}
                </div>
              </div>
              <Play size={16} strokeWidth={2} aria-hidden="true" />
            </button>

            <button
              type="button"
              className="sound-trigger"
              onClick={() =>
                triggerPlay(
                  "hit_sounds",
                  config.hitSounds.mode === "combo"
                    ? config.hitSounds.comboId
                    : config.hitSounds.headId,
                  true,
                  config.hitSounds.customHeadPath
                )
              }
            >
              <div>
                <div className="control-label">Preview headshot</div>
                <div className="control-hint">
                  {config.hitSounds.customHeadPath ? "Custom audio" : "Plays on critical hit"}
                </div>
              </div>
              <Play size={16} strokeWidth={2} aria-hidden="true" />
            </button>
          </div>

          <div className="custom-file-row">
            <div>
              <div className="control-label">Custom hit audio</div>
              <div className="control-hint">
                Use your own .wav, .mp3, .ogg, or .flac for body or headshot hits.
              </div>
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              <button
                type="button"
                className="icon-btn"
                onClick={() =>
                  onPickAudio((path) =>
                    onUpdate((p) => ({
                      ...p,
                      hitSounds: { ...p.hitSounds, customBodyPath: path },
                    }))
                  )
                }
              >
                <FolderOpen size={14} aria-hidden="true" />
                <span>Body file</span>
              </button>
              <button
                type="button"
                className="icon-btn"
                onClick={() =>
                  onPickAudio((path) =>
                    onUpdate((p) => ({
                      ...p,
                      hitSounds: { ...p.hitSounds, customHeadPath: path },
                    }))
                  )
                }
              >
                <FolderOpen size={14} aria-hidden="true" />
                <span>Headshot file</span>
              </button>
            </div>
          </div>
        </div>
      )}

      {selectedMod === "levelUpSound" &&
        renderCategorySound("level_up", "levelUpSound", bootstrap.levelUpPresets)}
      {selectedMod === "wallJumpSound" &&
        renderCategorySound("wall_jump", "wallJumpSound", bootstrap.wallJumpPresets)}
      {selectedMod === "woodenCratesSound" &&
        renderCategorySound("wooden_crates", "woodenCratesSound", bootstrap.woodenCratesPresets)}
      {selectedMod === "heavyCratesSound" &&
        renderCategorySound("heavy_crates", "heavyCratesSound", bootstrap.heavyCratesPresets)}
      {selectedMod === "goldenStatuesSound" &&
        renderCategorySound("golden_statues", "goldenStatuesSound", bootstrap.goldenStatuesPresets)}
    </main>
  );
};
