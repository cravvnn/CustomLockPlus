import React, { useEffect, useRef, useState } from "react";
import { getSoundWaveform } from "../api";
import { getOutlineWidth, ModConfig, ModId, PreviewAssets, SoundWaveform } from "../state/types";
import { applyBrightness } from "./ColorWheel";

interface LiveStageProps {
  config: ModConfig;
  selectedMod: ModId;
  previewAssets: PreviewAssets | null;
  previewLoading: boolean;
  pulseKey?: number;
  lastPlayedChannel?: "body" | "head" | "single";
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "");
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean.padEnd(6, "0").slice(0, 6);
  const n = parseInt(full, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/**
 * Renders a real Deadlock 3D hero PNG onto a canvas, applying either:
 * - "stock": untouched pixels
 * - "original": albedo tint preserving real shading, highlights, and metal contrast
 * - "matte": flattened bright uniform chroma with subtle form shading
 */
const HeroRecolorCanvas: React.FC<{
  src: string;
  mode: "stock" | "original" | "matte";
  tintHex: string;
  alt: string;
}> = ({ src, mode, tintHex, alt }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let cancelled = false;
    const img = new Image();
    img.onload = () => {
      if (cancelled || !canvasRef.current) return;
      const canvas = canvasRef.current;
      const w = img.naturalWidth || 280;
      const h = img.naturalHeight || 300;
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      if (!ctx) return;

      ctx.clearRect(0, 0, w, h);
      ctx.drawImage(img, 0, 0, w, h);

      if (mode === "stock") return;

      const frame = ctx.getImageData(0, 0, w, h);
      const data = frame.data;
      const [tr, tg, tb] = hexToRgb(tintHex);

      for (let i = 0; i < data.length; i += 4) {
        const a = data[i + 3];
        if (a < 8) continue;
        const r = data[i];
        const g = data[i + 1];
        const b = data[i + 2];
        const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;

        if (mode === "original") {
          // Preserves specular highlights and dark armor contrast like Source 2 albedo tint
          const shade = 0.28 + Math.pow(lum, 0.85) * 0.92;
          const spec = lum > 0.78 ? (lum - 0.78) * 140 : 0;
          data[i] = Math.min(255, Math.round(tr * shade + spec));
          data[i + 1] = Math.min(255, Math.round(tg * shade + spec));
          data[i + 2] = Math.min(255, Math.round(tb * shade + spec));
        } else {
          // Matte finish: flattened uniform high-visibility fill with subtle silhouette curvature
          const flat = 0.82 + lum * 0.2;
          data[i] = Math.min(255, Math.round(tr * flat));
          data[i + 1] = Math.min(255, Math.round(tg * flat));
          data[i + 2] = Math.min(255, Math.round(tb * flat));
        }
      }
      ctx.putImageData(frame, 0, 0);
    };
    img.src = src;
    return () => {
      cancelled = true;
    };
  }, [src, mode, tintHex]);

  return (
    <canvas
      ref={canvasRef}
      className="stage-hero-canvas"
      aria-label={alt}
    />
  );
};

/**
 * Renders a real Deadlock 3D cutout PNG with a crisp, shader-accurate solid silhouette outline
 * (Clean vs Thick) using multi-angle alpha dilation on an offscreen canvas.
 */
const HeroOutlineCanvas: React.FC<{
  src: string;
  outlineHex: string;
  thickness: number;
  alt: string;
}> = ({ src, outlineHex, thickness, alt }) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    let cancelled = false;
    const img = new Image();
    img.onload = () => {
      if (cancelled || !canvasRef.current) return;
      const canvas = canvasRef.current;
      const pad = Math.ceil(thickness) + 10;
      const w = (img.naturalWidth || 260) + pad * 2;
      const h = (img.naturalHeight || 280) + pad * 2;
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d");
      if (!ctx) return;

      // Prepare solid-colored silhouette mask on an offscreen canvas,
      // thresholding alpha so faint background smoke wisps do not get outlined.
      const mask = document.createElement("canvas");
      mask.width = img.naturalWidth || 260;
      mask.height = img.naturalHeight || 280;
      const mctx = mask.getContext("2d", { willReadFrequently: true });
      if (!mctx) return;
      mctx.drawImage(img, 0, 0);
      const maskData = mctx.getImageData(0, 0, mask.width, mask.height);
      const px = maskData.data;
      const [or, og, ob] = hexToRgb(outlineHex);
      for (let i = 0; i < px.length; i += 4) {
        if (px[i + 3] >= 185) {
          px[i] = or;
          px[i + 1] = og;
          px[i + 2] = ob;
          px[i + 3] = 255;
        } else {
          px[i + 3] = 0;
        }
      }
      mctx.putImageData(maskData, 0, 0);

      ctx.clearRect(0, 0, w, h);

      // Draw crisp solid outline ring around the real 3D hero cutout
      const steps = thickness > 7 ? 24 : 16;
      for (let i = 0; i < steps; i++) {
        const angle = (i / steps) * Math.PI * 2;
        const ox = Math.cos(angle) * thickness;
        const oy = Math.sin(angle) * thickness;
        ctx.drawImage(mask, pad + ox, pad + oy);
      }

      // Composite the real Deadlock render cleanly on top
      ctx.drawImage(img, pad, pad);
    };
    img.src = src;
    return () => {
      cancelled = true;
    };
  }, [src, outlineHex, thickness]);

  return (
    <canvas
      ref={canvasRef}
      className="stage-hero-canvas"
      aria-label={alt}
    />
  );
};

const WaveformBars: React.FC<{
  waveform: SoundWaveform | null;
  label: string;
  active: boolean;
}> = ({ waveform, label, active }) => {
  const peaks = waveform?.peaks ?? [];
  const durationLabel = waveform ? `${waveform.durationMs} ms` : "Loading...";

  return (
    <div className={`waveform-panel ${active ? "waveform-active" : ""}`}>
      <div className="waveform-meta">
        <span className="waveform-label">{label}</span>
        <span className="waveform-dur mono">{durationLabel}</span>
      </div>
      <div className="waveform-track" role="img" aria-label={`${label} PCM waveform`}>
        {peaks.length === 0
          ? Array.from({ length: 48 }).map((_, i) => (
              <span
                key={i}
                className="waveform-bar waveform-bar-idle"
                style={{ height: "14%" }}
              />
            ))
          : peaks.map((p, i) => {
              const pct = Math.max(8, Math.round(p * 100));
              return (
                <span
                  key={i}
                  className="waveform-bar"
                  style={{ height: `${pct}%` }}
                />
              );
            })}
      </div>
    </div>
  );
};

export const LiveStage: React.FC<LiveStageProps> = ({
  config,
  selectedMod,
  previewAssets,
  previewLoading,
  pulseKey = 0,
  lastPlayedChannel = "single",
}) => {
  const [bodyWave, setBodyWave] = useState<SoundWaveform | null>(null);
  const [headWave, setHeadWave] = useState<SoundWaveform | null>(null);
  const [singleWave, setSingleWave] = useState<SoundWaveform | null>(null);

  const isAudio =
    selectedMod === "hitSounds" ||
    selectedMod === "levelUpSound" ||
    selectedMod === "wallJumpSound" ||
    selectedMod === "woodenCratesSound" ||
    selectedMod === "heavyCratesSound" ||
    selectedMod === "goldenStatuesSound";

  // Load exact PCM16 waveforms from Rust whenever an audio mod or preset changes
  useEffect(() => {
    if (!isAudio) return;
    let cancelled = false;

    if (selectedMod === "hitSounds") {
      const hs = config.hitSounds;
      const bodyPreset = hs.mode === "combo" ? hs.comboId : hs.bodyId;
      const headPreset = hs.mode === "combo" ? hs.comboId : hs.headId;
      void getSoundWaveform("hit_sounds", bodyPreset, false, hs.customBodyPath).then(
        (w) => {
          if (!cancelled) setBodyWave(w);
        }
      );
      void getSoundWaveform("hit_sounds", headPreset, true, hs.customHeadPath).then(
        (w) => {
          if (!cancelled) setHeadWave(w);
        }
      );
      return () => {
        cancelled = true;
      };
    }

    const map: Record<
      string,
      { cat: string; presetId: string; customPath: string | null }
    > = {
      levelUpSound: {
        cat: "level_up",
        presetId: config.levelUpSound.presetId,
        customPath: config.levelUpSound.customPath,
      },
      wallJumpSound: {
        cat: "wall_jump",
        presetId: config.wallJumpSound.presetId,
        customPath: config.wallJumpSound.customPath,
      },
      woodenCratesSound: {
        cat: "wooden_crates",
        presetId: config.woodenCratesSound.presetId,
        customPath: config.woodenCratesSound.customPath,
      },
      heavyCratesSound: {
        cat: "heavy_crates",
        presetId: config.heavyCratesSound.presetId,
        customPath: config.heavyCratesSound.customPath,
      },
      goldenStatuesSound: {
        cat: "golden_statues",
        presetId: config.goldenStatuesSound.presetId,
        customPath: config.goldenStatuesSound.customPath,
      },
    };
    const info = map[selectedMod];
    if (info) {
      void getSoundWaveform(info.cat, info.presetId, false, info.customPath).then(
        (w) => {
          if (!cancelled) setSingleWave(w);
        }
      );
    }

    return () => {
      cancelled = true;
    };
  }, [
    isAudio,
    selectedMod,
    config.hitSounds,
    config.levelUpSound,
    config.wallJumpSound,
    config.woodenCratesSound,
    config.heavyCratesSound,
    config.goldenStatuesSound,
  ]);

  // 1. Audio mods: Real PCM16 waveforms from Rust synthesizer or custom file
  if (isAudio) {
    if (selectedMod === "hitSounds") {
      return (
        <div className="live-stage stage-audio-split" aria-label="Hit sound waveforms">
          <WaveformBars
            waveform={bodyWave}
            label={
              config.hitSounds.customBodyPath
                ? "Body shot · Custom audio"
                : "Body shot waveform"
            }
            active={pulseKey > 0 && lastPlayedChannel === "body"}
          />
          <WaveformBars
            waveform={headWave}
            label={
              config.hitSounds.customHeadPath
                ? "Headshot · Custom audio"
                : "Headshot waveform"
            }
            active={pulseKey > 0 && lastPlayedChannel === "head"}
          />
        </div>
      );
    }
    return (
      <div className="live-stage stage-audio-single" aria-label="Sound waveform">
        <WaveformBars
          waveform={singleWave}
          label="PCM16 output waveform (44.1 kHz)"
          active={pulseKey > 0}
        />
      </div>
    );
  }

  const backdropStyle: React.CSSProperties | undefined = previewAssets?.backdropPng
    ? { backgroundImage: `url(${previewAssets.backdropPng})` }
    : undefined;

  // 2. Hero Color: Real 3D Deadlock hero cutout (Stock vs Live Canvas Recolor)
  if (selectedMod === "heroColor") {
    const heroHex = applyBrightness(
      config.heroColor.hex,
      config.heroColor.brightness
    );
    const activeMode = config.heroColor.enabled
      ? config.heroColor.finish
      : "stock";

    return (
      <div className="live-stage stage-photo-split" aria-label="Hero color preview">
        {backdropStyle && <div className="stage-backdrop" style={backdropStyle} />}
        <div className="stage-split-col">
          {previewAssets?.heroEnemyPng ? (
            <HeroRecolorCanvas
              src={previewAssets.heroEnemyPng}
              mode="stock"
              tintHex={heroHex}
              alt="Stock Deadlock hero render"
            />
          ) : (
            <div className="stage-empty-note">
              {previewLoading
                ? "Loading hero render from Deadlock..."
                : "Select your Deadlock folder to preview real hero models."}
            </div>
          )}
          <span className="stage-caption">Stock hero</span>
        </div>

        <div className="stage-split-divider" />

        <div className="stage-split-col">
          {previewAssets?.heroEnemyPng ? (
            <HeroRecolorCanvas
              src={previewAssets.heroEnemyPng}
              mode={activeMode}
              tintHex={heroHex}
              alt="Recolored Deadlock hero render"
            />
          ) : (
            <div className="stage-swatch-fallback">
              <span
                className="stage-swatch-chip"
                style={{ backgroundColor: config.heroColor.enabled ? heroHex : "#6e655b" }}
              />
              <span className="mono">{config.heroColor.enabled ? heroHex : "Stock"}</span>
            </div>
          )}
          <span className="stage-caption mono">
            {config.heroColor.enabled
              ? `${config.heroColor.finish === "matte" ? "Matte" : "Original"} · ${heroHex}`
              : "Off · Stock"}
            {previewAssets?.totalHeroTextures
              ? ` · ${previewAssets.totalHeroTextures} textures`
              : ""}
          </span>
        </div>
      </div>
    );
  }

  // 3. Outlines: Real 3D Ally + Enemy renders with crisp shader-accurate alpha-edge outlines
  if (selectedMod === "outlines") {
    const enemyHex = config.outlines.enabled
      ? applyBrightness(
          config.outlines.enemyHex,
          config.outlines.enemyBrightness
        )
      : "#E61919";
    const allyHex = config.outlines.enabled
      ? applyBrightness(
          config.outlines.allyHex,
          config.outlines.allyBrightness
        )
      : "#D7C9AF";
    const widthPx = getOutlineWidth(config.outlines);
    const thickness = config.outlines.enabled ? widthPx : 2.5;

    return (
      <div className="live-stage stage-photo-split" aria-label="Hero outline preview">
        {backdropStyle && <div className="stage-backdrop" style={backdropStyle} />}
        <div className="stage-split-col">
          {previewAssets?.heroAllyPng ? (
            <HeroOutlineCanvas
              src={previewAssets.heroAllyPng}
              outlineHex={allyHex}
              thickness={thickness}
              alt="Ally hero outline preview"
            />
          ) : (
            <div className="stage-swatch-fallback">
              <span
                className="stage-swatch-chip"
                style={{ borderColor: allyHex, borderWidth: thickness }}
              />
              <span className="mono">{allyHex}</span>
            </div>
          )}
          <span className="stage-caption mono">
            Ally · {allyHex}
          </span>
        </div>

        <div className="stage-split-divider" />

        <div className="stage-split-col">
          {previewAssets?.heroEnemyPng ? (
            <HeroOutlineCanvas
              src={previewAssets.heroEnemyPng}
              outlineHex={enemyHex}
              thickness={thickness}
              alt="Enemy hero outline preview"
            />
          ) : (
            <div className="stage-swatch-fallback">
              <span
                className="stage-swatch-chip"
                style={{ borderColor: enemyHex, borderWidth: thickness }}
              />
              <span className="mono">{enemyHex}</span>
            </div>
          )}
          <span className="stage-caption mono">
            Enemy · {enemyHex} ·{" "}
            {config.outlines.enabled
              ? `${widthPx.toFixed(1)}px`
              : "Stock"}
          </span>
        </div>
      </div>
    );
  }

  // 4. Health Bars: Authentic Deadlock unit_status_v2 bars paired with real hero cards
  if (selectedMod === "enemyHealthBar" || selectedMod === "allyHealthBar") {
    const enemyHex = config.enemyHealthBar.enabled
      ? applyBrightness(
          config.enemyHealthBar.hex,
          config.enemyHealthBar.brightness
        )
      : "#FD4949";
    const allyHex = config.allyHealthBar.enabled
      ? applyBrightness(
          config.allyHealthBar.hex,
          config.allyHealthBar.brightness
        )
      : "#FFEFD7";
    const focusEnemy = selectedMod === "enemyHealthBar";

    return (
      <div className="live-stage stage-hud-bars" aria-label="Overhead health bar preview">
        {backdropStyle && <div className="stage-backdrop" style={backdropStyle} />}

        <div className={`hud-unit-card ${focusEnemy ? "hud-unit-focus" : "hud-unit-dim"}`}>
          {previewAssets?.heroHazePng && (
            <img
              src={previewAssets.heroHazePng}
              alt="Haze hero portrait"
              className="hud-portrait"
            />
          )}
          <div className="hud-unit-info">
            <div className="hud-unit-head">
              <span className="hud-unit-name">Enemy hero</span>
              <span className="hud-unit-hex mono">{enemyHex}</span>
            </div>
            <div className="deadlock-hp-frame">
              <div
                className="deadlock-hp-fill"
                style={{ width: "68%", backgroundColor: enemyHex }}
              />
              <div className="deadlock-hp-delta" style={{ left: "68%", width: "9%" }} />
              <div className="deadlock-hp-ticks" />
            </div>
            <span className="hud-unit-sub">
              {config.enemyHealthBar.enabled ? "Custom enemy bar" : "Stock enemy red"}
            </span>
          </div>
        </div>

        <div className={`hud-unit-card ${!focusEnemy ? "hud-unit-focus" : "hud-unit-dim"}`}>
          {previewAssets?.heroVindictaPng && (
            <img
              src={previewAssets.heroVindictaPng}
              alt="Vindicta hero portrait"
              className="hud-portrait"
            />
          )}
          <div className="hud-unit-info">
            <div className="hud-unit-head">
              <span className="hud-unit-name">Ally hero</span>
              <span className="hud-unit-hex mono">{allyHex}</span>
            </div>
            <div className="deadlock-hp-frame">
              <div
                className="deadlock-hp-fill"
                style={{ width: "84%", backgroundColor: allyHex }}
              />
              <div className="deadlock-hp-ticks" />
            </div>
            <span className="hud-unit-sub">
              {config.allyHealthBar.enabled ? "Custom ally bar" : "Stock ally cream"}
            </span>
          </div>
        </div>
      </div>
    );
  }

  // 5. Vindicta Scope: Real Deadlock scope_common_psd texture over real Midtown backdrop
  if (selectedMod === "vindictaScope") {
    return (
      <div className="live-stage stage-scope" aria-label="Vindicta scope preview">
        {previewAssets?.backdropPng ? (
          <img
            src={previewAssets.backdropPng}
            alt="Deadlock reticle preview backdrop"
            className="stage-scope-bg"
          />
        ) : (
          <div className="stage-scope-fallback-bg" />
        )}

        {!config.vindictaScope.enabled && (
          <div className="stage-scope-mask" aria-hidden="true">
            <div className="stage-scope-pillar" />
            {previewAssets?.scopeOverlayPng ? (
              <img
                src={previewAssets.scopeOverlayPng}
                alt="Stock Vindicta scope overlay"
                className="stage-scope-tex"
              />
            ) : (
              <div className="stage-scope-aperture" />
            )}
            <div className="stage-scope-pillar" />
          </div>
        )}

        <div className="stage-scope-reticle" aria-hidden="true">
          <span className="reticle-ring" />
          <span className="reticle-dot" />
        </div>

        <span className="stage-caption">
          {config.vindictaScope.enabled
            ? "Border removed · Full peripheral vision"
            : "Stock scope overlay"}
        </span>
      </div>
    );
  }

  // 6. Galaxy Sky: Exact equirectangular pixels rendered by our Rust Galaxy Sky cubemap shader
  if (selectedMod === "galaxySky") {
    return (
      <div className="live-stage stage-galaxy" aria-label="Galaxy sky preview">
        {config.galaxySky.enabled && previewAssets?.galaxySkyPng ? (
          <img
            src={previewAssets.galaxySkyPng}
            alt="Compiled Galaxy Sky cubemap panorama"
            className="stage-full-img"
          />
        ) : (
          <div
            className={`stage-galaxy-stock ${config.galaxySky.enabled ? "stage-galaxy-enabled-fallback" : ""}`}
          />
        )}
        <span className="stage-caption">
          {config.galaxySky.enabled
            ? "Exact VPK skybox render · 6 seamless 512px cubemap faces"
            : "Off · Stock Midtown dusk & winter skyboxes"}
        </span>
      </div>
    );
  }

  // 7. Map Textures: Real Midtown architectural surface reflectivity colors sampled from pak01_dir.vpk
  if (selectedMod === "mapTextures") {
    const surfaces = previewAssets?.mapSurfaces ?? [];
    return (
      <div className="live-stage stage-map-palette" aria-label="Midtown surface palette">
        <div className="map-palette-head">
          <span className="map-palette-title">
            {config.mapTextures.enabled
              ? "Midtown materials flattened to reflectivity-matched tones"
              : "Off · Original detailed Midtown world textures"}
          </span>
          {previewAssets && (
            <span className="mono map-palette-count">
              {previewAssets.totalMapSurfaces} Midtown surfaces
            </span>
          )}
        </div>

        <div className={`map-swatch-grid ${config.mapTextures.enabled ? "" : "map-swatch-dim"}`}>
          {surfaces.map((s) => (
            <div className="map-swatch-tile" key={s.category}>
              <div
                className="map-swatch-fill"
                style={{ backgroundColor: s.hex }}
              />
              <div className="map-swatch-info">
                <span className="map-swatch-cat">{s.category}</span>
                <span className="map-swatch-hex mono">{s.hex}</span>
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  // 8. Soul Orbs: Clean photometric specimen over dimmed real Deadlock backdrop
  const orbAlly = config.soulOrbs.enabled
    ? applyBrightness(config.soulOrbs.hex, config.soulOrbs.brightness)
    : "#78E0B2";
  const orbEnemy = config.soulOrbs.enabled
    ? config.soulOrbs.mode === "per_team"
      ? applyBrightness(
          config.soulOrbs.enemyHex,
          config.soulOrbs.enemyBrightness
        )
      : orbAlly
    : "#F29D4B";

  return (
    <div className="live-stage stage-orbs" aria-label="Soul orb preview">
      {backdropStyle && <div className="stage-backdrop" style={backdropStyle} />}
      <div className="orb-specimen">
        <div
          className="orb-sphere"
          style={{
            background: `radial-gradient(circle at 35% 32%, #ffffff 0%, ${orbAlly} 42%, rgba(0,0,0,0) 72%)`,
            boxShadow: `0 0 28px ${orbAlly}66`,
          }}
        />
        <div className="orb-meta">
          <span className="orb-title">Ally / Secure orb</span>
          <span className="mono orb-hex">{orbAlly}</span>
        </div>
      </div>

      <div className="stage-split-divider" />

      <div className="orb-specimen">
        <div
          className="orb-sphere"
          style={{
            background: `radial-gradient(circle at 35% 32%, #ffffff 0%, ${orbEnemy} 42%, rgba(0,0,0,0) 72%)`,
            boxShadow: `0 0 28px ${orbEnemy}66`,
          }}
        />
        <div className="orb-meta">
          <span className="orb-title">Enemy / Deny orb</span>
          <span className="mono orb-hex">{orbEnemy}</span>
        </div>
      </div>
    </div>
  );
};
