import React from "react";
import {
  ArrowUpCircle,
  Box,
  Crosshair,
  Footprints,
  HeartPulse,
  Map,
  Orbit,
  Package,
  Palette,
  Scan,
  Shield,
  Sparkles,
  Trophy,
  Volume2,
} from "lucide-react";
import {
  AppBootstrap,
  ConflictEntry,
  getOutlineWidth,
  MOD_CATALOG,
  ModConfig,
  ModId,
  ModMeta,
  SoundPresetInfo,
} from "../state/types";
import { applyBrightness } from "./ColorWheel";

interface ModRailProps {
  config: ModConfig;
  bootstrap: AppBootstrap;
  selectedMod: ModId;
  conflicts: ConflictEntry[];
  onSelect: (id: ModId) => void;
  onToggle: (id: ModId) => void;
}

const GROUPS: { key: ModMeta["group"]; label: string }[] = [
  { key: "visuals", label: "Visuals" },
  { key: "hud", label: "HUD & Aim" },
  { key: "audio", label: "Audio" },
];

function renderIcon(id: ModId) {
  const props = { size: 16, strokeWidth: 1.75, "aria-hidden": true as const };
  switch (id) {
    case "heroColor": return <Palette {...props} />;
    case "soulOrbs": return <Orbit {...props} />;
    case "outlines": return <Scan {...props} />;
    case "mapTextures": return <Map {...props} />;
    case "galaxySky": return <Sparkles {...props} />;
    case "enemyHealthBar": return <HeartPulse {...props} />;
    case "allyHealthBar": return <Shield {...props} />;
    case "vindictaScope": return <Crosshair {...props} />;
    case "hitSounds": return <Volume2 {...props} />;
    case "levelUpSound": return <ArrowUpCircle {...props} />;
    case "wallJumpSound": return <Footprints {...props} />;
    case "woodenCratesSound": return <Box {...props} />;
    case "heavyCratesSound": return <Package {...props} />;
    case "goldenStatuesSound": return <Trophy {...props} />;
  }
}

function formatPresetId(id: string): string {
  return id
    .split("_")
    .filter(Boolean)
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
    .join(" ");
}

function findPresetName(list: SoundPresetInfo[], id: string): string {
  return list.find((p) => p.id === id)?.name ?? formatPresetId(id);
}

function getRowPreview(
  id: ModId,
  cfg: ModConfig,
  bootstrap: AppBootstrap
): { swatches?: string[]; text: string } {
  switch (id) {
    case "heroColor": {
      const c = applyBrightness(cfg.heroColor.hex, cfg.heroColor.brightness);
      return {
        swatches: [c],
        text: cfg.heroColor.finish === "matte" ? `${c} · Matte` : `${c} · Original`,
      };
    }
    case "enemyHealthBar": {
      const c = applyBrightness(cfg.enemyHealthBar.hex, cfg.enemyHealthBar.brightness);
      return { swatches: [c], text: c };
    }
    case "allyHealthBar": {
      const c = applyBrightness(cfg.allyHealthBar.hex, cfg.allyHealthBar.brightness);
      return { swatches: [c], text: c };
    }
    case "soulOrbs": {
      const a = applyBrightness(cfg.soulOrbs.hex, cfg.soulOrbs.brightness);
      if (cfg.soulOrbs.mode === "per_team") {
        const e = applyBrightness(cfg.soulOrbs.enemyHex, cfg.soulOrbs.enemyBrightness);
        return { swatches: [a, e], text: "Per team" };
      }
      return { swatches: [a], text: a };
    }
    case "outlines": {
      const e = applyBrightness(cfg.outlines.enemyHex, cfg.outlines.enemyBrightness);
      const a = applyBrightness(cfg.outlines.allyHex, cfg.outlines.allyBrightness);
      const w = getOutlineWidth(cfg.outlines);
      const label =
        cfg.outlines.style === "extra_thick"
          ? "Extra thick"
          : cfg.outlines.style === "thick"
            ? "Thick"
            : "Clean";
      return {
        swatches: [e, a],
        text: `${label} · ${w.toFixed(1)}px`,
      };
    }
    case "mapTextures":
      return { text: "Flat Midtown surfaces" };
    case "galaxySky":
      return { text: "Dusk & winter skybox" };
    case "vindictaScope":
      return { text: "No black border" };
    case "hitSounds": {
      if (cfg.hitSounds.customBodyPath || cfg.hitSounds.customHeadPath) {
        return { text: "Custom audio" };
      }
      const comboName = (cid: string) =>
        bootstrap.hitCombos.find((c) => c.id === cid)?.name ?? formatPresetId(cid);
      return {
        text:
          cfg.hitSounds.mode === "combo"
            ? comboName(cfg.hitSounds.comboId)
            : `${comboName(cfg.hitSounds.bodyId)} / ${comboName(cfg.hitSounds.headId)}`,
      };
    }
    case "levelUpSound":
      return {
        text: cfg.levelUpSound.customPath
          ? "Custom audio"
          : findPresetName(bootstrap.levelUpPresets, cfg.levelUpSound.presetId),
      };
    case "wallJumpSound":
      return {
        text: cfg.wallJumpSound.customPath
          ? "Custom audio"
          : findPresetName(bootstrap.wallJumpPresets, cfg.wallJumpSound.presetId),
      };
    case "woodenCratesSound":
      return {
        text: cfg.woodenCratesSound.customPath
          ? "Custom audio"
          : findPresetName(bootstrap.woodenCratesPresets, cfg.woodenCratesSound.presetId),
      };
    case "heavyCratesSound":
      return {
        text: cfg.heavyCratesSound.customPath
          ? "Custom audio"
          : findPresetName(bootstrap.heavyCratesPresets, cfg.heavyCratesSound.presetId),
      };
    case "goldenStatuesSound":
      return {
        text: cfg.goldenStatuesSound.customPath
          ? "Custom audio"
          : findPresetName(bootstrap.goldenStatuesPresets, cfg.goldenStatuesSound.presetId),
      };
  }
}

export const ModRail: React.FC<ModRailProps> = ({
  config,
  bootstrap,
  selectedMod,
  conflicts,
  onSelect,
  onToggle,
}) => {
  const conflictByMod = new Set(
    conflicts.filter((c) => c.loadsBeforeOurs).map((c) => c.modId)
  );

  return (
    <nav className="mod-rail" aria-label="Mod categories">
      {GROUPS.map((group) => {
        const items = MOD_CATALOG.filter((m) => m.group === group.key);
        const activeInGroup = items.filter((m) => config[m.id].enabled).length;
        return (
          <div className="rail-group" key={group.key}>
            <div className="rail-group-title">
              <span>{group.label}</span>
              <span className="mono">{activeInGroup}/{items.length}</span>
            </div>
            {items.map((mod) => {
              const enabled = config[mod.id].enabled;
              const isSelected = selectedMod === mod.id;
              const preview = getRowPreview(mod.id, config, bootstrap);
              const covered = conflictByMod.has(mod.id);

              return (
                <div
                  key={mod.id}
                  role="button"
                  tabIndex={0}
                  className={`rail-row${isSelected ? " selected" : ""}${enabled ? " enabled" : ""}`}
                  onClick={() => onSelect(mod.id)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" || e.key === " ") {
                      e.preventDefault();
                      onSelect(mod.id);
                    }
                  }}
                >
                  <span className="rail-row-icon">{renderIcon(mod.id)}</span>
                  <span className="rail-row-body">
                    <span className="rail-row-title">{mod.label}</span>
                    <span className="rail-row-meta">
                      {covered && (
                        <span
                          className="dot dot-warn"
                          title="Covered by another VPK in addons"
                        />
                      )}
                      {preview.swatches?.map((hex, i) => (
                        <span
                          key={i}
                          className="swatch-dot"
                          style={{ backgroundColor: hex }}
                          aria-hidden="true"
                        />
                      ))}
                      <span className="rail-row-meta-text">
                        {covered ? "Overridden" : preview.text}
                      </span>
                    </span>
                  </span>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={enabled}
                    aria-label={`Toggle ${mod.label}`}
                    className="switch"
                    onClick={(e) => {
                      e.stopPropagation();
                      onToggle(mod.id);
                    }}
                  />
                </div>
              );
            })}
          </div>
        );
      })}
    </nav>
  );
};
