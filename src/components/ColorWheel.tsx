import React, { useEffect, useRef } from "react";

export interface PresetColor {
  name: string;
  hex: string;
}

export const COLOR_PRESETS: PresetColor[] = [
  { name: "Yellow", hex: "#FFFF00" },
  { name: "Green", hex: "#14FF4B" },
  { name: "Cyan", hex: "#00F5FF" },
  { name: "Blue", hex: "#2E7BFF" },
  { name: "Violet", hex: "#9E4BFF" },
  { name: "Fuchsia", hex: "#FF00E5" },
  { name: "Red", hex: "#FF2A42" },
  { name: "Orange", hex: "#FF7A1A" },
  { name: "Ivory", hex: "#F5E8C7" },
];

export function hexToRgb(hex: string): [number, number, number] {
  const c = hex.replace("#", "").trim();
  if (c.length !== 6) return [255, 255, 0];
  return [
    parseInt(c.slice(0, 2), 16) || 0,
    parseInt(c.slice(2, 4), 16) || 0,
    parseInt(c.slice(4, 6), 16) || 0,
  ];
}

export function rgbToHex(r: number, g: number, b: number): string {
  const h = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, "0")
      .toUpperCase();
  return `#${h(r)}${h(g)}${h(b)}`;
}

export function applyBrightness(hex: string, brightness: number): string {
  const [r, g, b] = hexToRgb(hex);
  const m = Math.max(10, Math.min(150, brightness)) / 100;
  return rgbToHex(r * m, g * m, b * m);
}

function rgbToHsv(r: number, g: number, b: number): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const d = max - min;
  let h = 0;
  if (d !== 0) {
    if (max === r) h = ((g - b) / d) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  const s = max === 0 ? 0 : d / max;
  return [h, s, max];
}

function hsvToRgb(h: number, s: number, v: number): [number, number, number] {
  const c = v * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = v - c;
  let rp = 0,
    gp = 0,
    bp = 0;
  if (h < 60) [rp, gp, bp] = [c, x, 0];
  else if (h < 120) [rp, gp, bp] = [x, c, 0];
  else if (h < 180) [rp, gp, bp] = [0, c, x];
  else if (h < 240) [rp, gp, bp] = [0, x, c];
  else if (h < 300) [rp, gp, bp] = [x, 0, c];
  else [rp, gp, bp] = [c, 0, x];
  return [
    Math.round((rp + m) * 255),
    Math.round((gp + m) * 255),
    Math.round((bp + m) * 255),
  ];
}

interface ColorEditorProps {
  hex: string;
  brightness: number;
  onChange: (hex: string, brightness: number) => void;
}

export const ColorEditor: React.FC<ColorEditorProps> = ({
  hex,
  brightness,
  onChange,
}) => {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const draggingRef = useRef(false);
  const [r, g, b] = hexToRgb(hex);
  const [h, s] = rgbToHsv(r, g, b);
  const effectiveHex = applyBrightness(hex, brightness);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const size = 176;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = size * dpr;
    canvas.height = size * dpr;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const img = ctx.createImageData(canvas.width, canvas.height);
    const cx = canvas.width / 2;
    const cy = canvas.height / 2;
    const radius = canvas.width / 2 - 2 * dpr;

    for (let y = 0; y < canvas.height; y++) {
      for (let x = 0; x < canvas.width; x++) {
        const dx = x - cx;
        const dy = y - cy;
        const dist = Math.sqrt(dx * dx + dy * dy);
        if (dist <= radius) {
          let angle = (Math.atan2(dy, dx) * 180) / Math.PI;
          if (angle < 0) angle += 360;
          const sat = Math.min(1, dist / radius);
          const [pr, pg, pb] = hsvToRgb(angle, sat, 1);
          const idx = (y * canvas.width + x) * 4;
          img.data[idx] = pr;
          img.data[idx + 1] = pg;
          img.data[idx + 2] = pb;
          img.data[idx + 3] = 255;
        }
      }
    }
    ctx.putImageData(img, 0, 0);

    // Subtle rim
    ctx.strokeStyle = "rgba(242, 237, 228, 0.16)";
    ctx.lineWidth = 1.5 * dpr;
    ctx.beginPath();
    ctx.arc(cx, cy, radius, 0, Math.PI * 2);
    ctx.stroke();

    // Active reticle marker
    const rad = (h * Math.PI) / 180;
    const mx = cx + Math.cos(rad) * s * radius;
    const my = cy + Math.sin(rad) * s * radius;
    ctx.beginPath();
    ctx.arc(mx, my, 7 * dpr, 0, Math.PI * 2);
    ctx.fillStyle = effectiveHex;
    ctx.fill();
    ctx.lineWidth = 2.5 * dpr;
    ctx.strokeStyle = "#121110";
    ctx.stroke();
    ctx.lineWidth = 1.5 * dpr;
    ctx.strokeStyle = "#f2ede4";
    ctx.stroke();
  }, [h, s, effectiveHex]);

  const pickAt = (clientX: number, clientY: number) => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const cx = rect.width / 2;
    const cy = rect.height / 2;
    const dx = clientX - rect.left - cx;
    const dy = clientY - rect.top - cy;
    const radius = rect.width / 2 - 2;
    let angle = (Math.atan2(dy, dx) * 180) / Math.PI;
    if (angle < 0) angle += 360;
    const sat = Math.min(1, Math.sqrt(dx * dx + dy * dy) / radius);
    const [nr, ng, nb] = hsvToRgb(angle, sat, 1);
    onChange(rgbToHex(nr, ng, nb), brightness);
  };

  return (
    <div className="control-section">
      <div className="color-workbench">
        <div className="wheel-box">
          <canvas
            ref={canvasRef}
            className="wheel-canvas"
            aria-label="Color wheel"
            onPointerDown={(e) => {
              draggingRef.current = true;
              (e.target as HTMLElement).setPointerCapture(e.pointerId);
              pickAt(e.clientX, e.clientY);
            }}
            onPointerMove={(e) => {
              if (draggingRef.current) pickAt(e.clientX, e.clientY);
            }}
            onPointerUp={() => {
              draggingRef.current = false;
            }}
          />
        </div>

        <div className="sliders-col">
          <div className="hex-bar">
            <div
              className="hex-preview"
              style={{ backgroundColor: effectiveHex }}
              aria-hidden="true"
            />
            <input
              type="text"
              className="hex-input"
              aria-label="Hex color code"
              value={hex.toUpperCase()}
              maxLength={7}
              onChange={(e) => {
                const v = e.target.value.toUpperCase();
                if (/^#?[0-9A-F]{0,6}$/.test(v)) {
                  const formatted = v.startsWith("#") ? v : `#${v}`;
                  onChange(formatted, brightness);
                }
              }}
            />
            <button
              type="button"
              className="icon-btn"
              onClick={() => void navigator.clipboard?.writeText(effectiveHex)}
            >
              Copy
            </button>
            {brightness !== 100 && (
              <span className="control-hint mono">
                Output {effectiveHex}
              </span>
            )}
          </div>

          <div className="slider-row">
            <label className="slider-label" htmlFor="slider-r">Red</label>
            <input
              id="slider-r"
              type="range"
              min={0}
              max={255}
              value={r}
              style={{
                background: `linear-gradient(90deg, ${rgbToHex(0, g, b)}, ${rgbToHex(255, g, b)})`,
              }}
              onChange={(e) => onChange(rgbToHex(Number(e.target.value), g, b), brightness)}
            />
            <span className="slider-val">{r}</span>
          </div>

          <div className="slider-row">
            <label className="slider-label" htmlFor="slider-g">Green</label>
            <input
              id="slider-g"
              type="range"
              min={0}
              max={255}
              value={g}
              style={{
                background: `linear-gradient(90deg, ${rgbToHex(r, 0, b)}, ${rgbToHex(r, 255, b)})`,
              }}
              onChange={(e) => onChange(rgbToHex(r, Number(e.target.value), b), brightness)}
            />
            <span className="slider-val">{g}</span>
          </div>

          <div className="slider-row">
            <label className="slider-label" htmlFor="slider-b">Blue</label>
            <input
              id="slider-b"
              type="range"
              min={0}
              max={255}
              value={b}
              style={{
                background: `linear-gradient(90deg, ${rgbToHex(r, g, 0)}, ${rgbToHex(r, g, 255)})`,
              }}
              onChange={(e) => onChange(rgbToHex(r, g, Number(e.target.value)), brightness)}
            />
            <span className="slider-val">{b}</span>
          </div>

          <div className="slider-row">
            <label className="slider-label" htmlFor="slider-br">Brightness</label>
            <input
              id="slider-br"
              type="range"
              min={20}
              max={140}
              value={brightness}
              style={{
                background: `linear-gradient(90deg, #1b1917, ${hex})`,
              }}
              onChange={(e) => onChange(hex, Number(e.target.value))}
            />
            <span className="slider-val">{brightness}%</span>
          </div>
        </div>
      </div>

      <div className="swatches-grid" role="group" aria-label="Color presets">
        {COLOR_PRESETS.map((p) => {
          const isActive = hex.toUpperCase() === p.hex;
          return (
            <button
              key={p.name}
              type="button"
              className={`swatch-btn${isActive ? " active" : ""}`}
              onClick={() => onChange(p.hex, brightness)}
            >
              <span
                className="swatch-circle"
                style={{ backgroundColor: p.hex }}
                aria-hidden="true"
              />
              <span className="swatch-name">{p.name}</span>
            </button>
          );
        })}
      </div>
    </div>
  );
};
