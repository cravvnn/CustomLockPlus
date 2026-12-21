import React, { useState } from "react";
import { Clipboard, Copy, Download, FolderOpen, RefreshCw, RotateCcw, Sparkles, Upload, X } from "lucide-react";
import {
  APP_VERSION,
  ConflictEntry,
  decodeShareCode,
  DisabledModInfo,
  encodeShareCode,
  HistoryEntry,
  ModConfig,
  normalizeImportedConfig,
  ReviewPlan,
  sanitizeConfigForShare,
  STARTER_PRESETS,
} from "../state/types";

interface ReviewModalProps {
  plan: ReviewPlan;
  busy: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}

export const ReviewModal: React.FC<ReviewModalProps> = ({
  plan,
  busy,
  onCancel,
  onConfirm,
}) => (
  <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="review-title">
    <div className="modal-panel">
      <div className="modal-head">
        <h2 id="review-title" className="modal-title">Review changes</h2>
        <button type="button" className="icon-btn" onClick={onCancel} aria-label="Close">
          <X size={15} />
        </button>
      </div>
      <div className="modal-body">
        <div className="control-hint">
          {plan.totalFiles === 0
            ? "All mods are switched off. Applying will remove CustomLock+'s VPK and leave your other mods untouched."
            : `Writes ${plan.totalFiles} compiled files into citadel/addons/${plan.targetVpkName}.`}
        </div>

        {plan.deadlockRunning && (
          <div className="control-hint" style={{ color: "var(--status-warn)" }}>
            Deadlock is currently running. CustomLock+ will stage this VPK safely and swap it into citadel/addons the moment you close Deadlock.
          </div>
        )}

        {plan.willMountAddons && (
          <div className="control-hint">
            Also adds <span className="mono">Game citadel/addons</span> to{" "}
            <span className="mono">gameinfo.gi</span> (with an automatic backup first).
          </div>
        )}

        {plan.mods.length > 0 && (
          <div>
            {plan.mods.map((m) => (
              <div className="list-row" key={m.modId}>
                <span className="control-label">{m.label}</span>
                <span className="control-hint mono">{m.fileCount} files</span>
              </div>
            ))}
          </div>
        )}

        {plan.conflicts.length > 0 && (
          <div className="control-hint" style={{ color: "var(--status-warn)" }}>
            {plan.conflicts.some((c) => c.loadsBeforeOurs)
              ? `${new Set(plan.conflicts.filter((c) => c.loadsBeforeOurs).map((c) => c.vpkName)).size} existing addon VPK(s) load before CustomLock+ and will override overlapping mods. Open Conflicts after applying to move CustomLock+ to pak01_dir.vpk (keeps both mods) or move the conflict aside.`
              : `${new Set(plan.conflicts.map((c) => c.vpkName)).size} existing addon VPK(s) overlap some of these files. You can manage them from the Conflicts panel.`}
          </div>
        )}
      </div>
      <div className="modal-foot">
        <button type="button" className="btn" onClick={onCancel} disabled={busy}>
          Cancel
        </button>
        <button type="button" className="btn btn-primary" onClick={onConfirm} disabled={busy}>
          {busy
            ? "Building VPK..."
            : plan.deadlockRunning
              ? "Stage for next launch"
              : "Apply to Deadlock"}
        </button>
      </div>
    </div>
  </div>
);

interface RestoreModalProps {
  history: HistoryEntry[];
  busy: boolean;
  onClose: () => void;
  onRestore: (id: string) => void;
}

export const RestoreModal: React.FC<RestoreModalProps> = ({
  history,
  busy,
  onClose,
  onRestore,
}) => (
  <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="restore-title">
    <div className="modal-panel">
      <div className="modal-head">
        <h2 id="restore-title" className="modal-title">Restore previous state</h2>
        <button type="button" className="icon-btn" onClick={onClose} aria-label="Close">
          <X size={15} />
        </button>
      </div>
      <div className="modal-body">
        <div className="control-hint">
          CustomLock+ keeps up to 12 snapshots. Restoring rewinds to that state and removes newer entries above it.
        </div>
        {history.length === 0 ? (
          <div className="control-hint">No snapshots recorded yet.</div>
        ) : (
          <div>
            {history.map((h) => (
              <div className="list-row" key={h.id}>
                <div>
                  <div className="control-label">{h.action} · {h.timestamp}</div>
                  <div className="control-hint">{h.summary}</div>
                </div>
                <button
                  type="button"
                  className="btn"
                  disabled={busy}
                  onClick={() => onRestore(h.id)}
                >
                  <RotateCcw size={14} aria-hidden="true" />
                  <span>Restore</span>
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
      <div className="modal-foot">
        <button type="button" className="btn" onClick={onClose}>
          Close
        </button>
      </div>
    </div>
  </div>
);

interface ConflictModalProps {
  conflicts: ConflictEntry[];
  disabledMods: DisabledModInfo[];
  managedVpkName: string | null;
  busy: boolean;
  onClose: () => void;
  onPrioritize: () => void;
  onDisableVpk: (vpkName: string) => void;
  onRestoreDisabled: (vpkName: string) => void;
}

export const ConflictModal: React.FC<ConflictModalProps> = ({
  conflicts,
  disabledMods,
  managedVpkName,
  busy,
  onClose,
  onPrioritize,
  onDisableVpk,
  onRestoreDisabled,
}) => {
  const byVpk = new Map<string, ConflictEntry[]>();
  for (const c of conflicts) {
    const list = byVpk.get(c.vpkName) ?? [];
    list.push(c);
    byVpk.set(c.vpkName, list);
  }
  const overriddenByEarlier =
    conflicts.some((c) => c.loadsBeforeOurs) &&
    managedVpkName !== null &&
    managedVpkName.toLowerCase() !== "pak01_dir.vpk";

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="conflict-title">
      <div className="modal-panel">
        <div className="modal-head">
          <h2 id="conflict-title" className="modal-title">Mod conflicts</h2>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Close">
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="control-hint">
            Lower-numbered VPKs (like <span className="mono">pak01_dir.vpk</span>) load first and win conflicts in Deadlock. You can either prioritize CustomLock+ (keeping all other mods active) or move a conflicting VPK to{" "}
            <span className="mono">citadel/addons_disabled</span>.
          </div>

          {overriddenByEarlier && (
            <div className="list-row">
              <div>
                <div className="control-label">CustomLock+ is currently {managedVpkName}</div>
                <div className="control-hint">
                  Swap CustomLock+ into pak01_dir.vpk so your active mods take priority while keeping your other mods installed.
                </div>
              </div>
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={onPrioritize}
              >
                Make pak01
              </button>
            </div>
          )}

          {byVpk.size === 0 ? (
            <div className="control-hint">No conflicting mods detected in addons.</div>
          ) : (
            <div>
              {Array.from(byVpk.entries()).map(([vpkName, items]) => (
                <div className="list-row" key={vpkName}>
                  <div>
                    <div className="control-label mono">
                      {vpkName}
                      {items.some((i) => i.loadsBeforeOurs) ? " · loads before CustomLock+" : ""}
                    </div>
                    <div className="control-hint">
                      {items
                        .map((i) => `Covers ${i.modLabel} (${i.overlapCount} files)`)
                        .join(" · ")}
                    </div>
                  </div>
                  <button
                    type="button"
                    className="btn"
                    disabled={busy}
                    onClick={() => onDisableVpk(vpkName)}
                  >
                    Move aside
                  </button>
                </div>
              ))}
            </div>
          )}

          {disabledMods.length > 0 && (
            <div style={{ paddingTop: 8 }}>
              <div className="control-label" style={{ marginBottom: 6 }}>
                In addons_disabled
              </div>
              {disabledMods.map((d) => (
                <div className="list-row" key={d.vpkName}>
                  <span className="mono">{d.vpkName}</span>
                  <button
                    type="button"
                    className="icon-btn"
                    disabled={busy}
                    onClick={() => onRestoreDisabled(d.vpkName)}
                  >
                    <RotateCcw size={14} aria-hidden="true" />
                    <span>Restore</span>
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
        <div className="modal-foot">
          <button type="button" className="btn" onClick={onClose}>
            Done
          </button>
        </div>
      </div>
    </div>
  );
};

interface SettingsModalProps {
  deadlockDir: string | null;
  addonsMounted: boolean;
  managedVpkName: string | null;
  config: ModConfig;
  autoCheckUpdates: boolean;
  updateChecking: boolean;
  updateStatus: string;
  onClose: () => void;
  onPickFolder: () => void;
  onImportProfile: (cfg: ModConfig, toast?: string) => void;
  onToggleAutoCheckUpdates: (enabled: boolean) => void;
  onCheckUpdatesNow: () => void;
  onCopyDebugInfo: () => void;
  onToast: (message: string) => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  deadlockDir,
  addonsMounted,
  managedVpkName,
  config,
  autoCheckUpdates,
  updateChecking,
  updateStatus,
  onClose,
  onPickFolder,
  onImportProfile,
  onToggleAutoCheckUpdates,
  onCheckUpdatesNow,
  onCopyDebugInfo,
  onToast,
}) => {
  const [pasteOpen, setPasteOpen] = useState(false);
  const [codeInput, setCodeInput] = useState("");
  const [codeError, setCodeError] = useState<string | null>(null);

  const handleExportJson = () => {
    const blob = new Blob(
      [JSON.stringify(sanitizeConfigForShare(config), null, 2)],
      { type: "application/json" }
    );
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "customlock-plus-profile.json";
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleImportJson = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const parsed = normalizeImportedConfig(JSON.parse(String(reader.result)));
        if (parsed) {
          onImportProfile(parsed);
          onClose();
        } else {
          setCodeError("That file is not a valid CustomLock+ profile.");
        }
      } catch {
        setCodeError("Could not parse JSON profile file.");
      }
    };
    reader.readAsText(file);
  };

  const handleCopyCode = async () => {
    const code = encodeShareCode(config);
    try {
      await navigator.clipboard.writeText(code);
      onToast("Copied loadout code to clipboard.");
    } catch {
      setCodeError("Could not access clipboard.");
    }
  };

  const handleApplyCode = () => {
    const parsed = decodeShareCode(codeInput);
    if (!parsed) {
      setCodeError("Invalid loadout code. Paste a CLP1:... code or JSON.");
      return;
    }
    setCodeError(null);
    setCodeInput("");
    setPasteOpen(false);
    onImportProfile(parsed, "Loaded loadout code into draft. Review and apply when ready.");
    onClose();
  };

  return (
    <div className="modal-backdrop" role="dialog" aria-modal="true" aria-labelledby="settings-title">
      <div className="modal-panel">
        <div className="modal-head">
          <h2 id="settings-title" className="modal-title">Settings</h2>
          <button type="button" className="icon-btn" onClick={onClose} aria-label="Close">
            <X size={15} />
          </button>
        </div>
        <div className="modal-body">
          <div className="list-row">
            <div>
              <div className="control-label">Deadlock folder</div>
              <div className="control-hint mono">{deadlockDir ?? "Not selected"}</div>
            </div>
            <button type="button" className="btn" onClick={onPickFolder}>
              <FolderOpen size={14} aria-hidden="true" />
              <span>Change</span>
            </button>
          </div>

          <div className="list-row">
            <div>
              <div className="control-label">Addon mount status</div>
              <div className="control-hint">
                {addonsMounted
                  ? "gameinfo.gi mounts citadel/addons above citadel."
                  : managedVpkName
                    ? "gameinfo.gi was reset by a Deadlock update. Use Re-enable mods."
                    : "gameinfo.gi will mount citadel/addons automatically on Apply."}
              </div>
            </div>
            <span className="mono control-hint">
              {managedVpkName ?? "No VPK installed"}
            </span>
          </div>

          <div className="settings-block">
            <div className="control-label">Starter presets</div>
            <div className="control-hint">
              Load a curated starting loadout into your draft (you still review before applying).
            </div>
            <div className="preset-chip-row">
              {STARTER_PRESETS.map((preset) => (
                <button
                  key={preset.id}
                  type="button"
                  className="icon-btn"
                  title={preset.description}
                  onClick={() => {
                    onImportProfile(
                      preset.config,
                      `Loaded "${preset.name}" into draft. Review and apply when ready.`
                    );
                    onClose();
                  }}
                >
                  <Sparkles size={13} aria-hidden="true" />
                  <span>{preset.name}</span>
                </button>
              ))}
            </div>
          </div>

          <div className="settings-block">
            <div className="control-label">Shareable profile</div>
            <div className="control-hint">
              Copy a one-line loadout code for Discord/chat, or save and load a JSON file. Local audio file paths are stripped automatically.
            </div>
            <div className="preset-chip-row">
              <button type="button" className="icon-btn" onClick={() => void handleCopyCode()}>
                <Copy size={14} aria-hidden="true" />
                <span>Copy code</span>
              </button>
              <button
                type="button"
                className="icon-btn"
                onClick={() => {
                  setPasteOpen((v) => !v);
                  setCodeError(null);
                }}
              >
                <Clipboard size={14} aria-hidden="true" />
                <span>Paste code</span>
              </button>
              <button type="button" className="icon-btn" onClick={handleExportJson}>
                <Download size={14} aria-hidden="true" />
                <span>Save JSON</span>
              </button>
              <label className="icon-btn" style={{ cursor: "pointer" }}>
                <Upload size={14} aria-hidden="true" />
                <span>Load JSON</span>
                <input
                  type="file"
                  accept="application/json"
                  style={{ display: "none" }}
                  onChange={handleImportJson}
                />
              </label>
            </div>
            {pasteOpen && (
              <div className="code-paste-row">
                <input
                  type="text"
                  className="code-paste-input mono"
                  placeholder="Paste CLP1:... loadout code"
                  value={codeInput}
                  onChange={(e) => setCodeInput(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") handleApplyCode();
                  }}
                />
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={!codeInput.trim()}
                  onClick={handleApplyCode}
                >
                  Load
                </button>
              </div>
            )}
            {codeError && (
              <div className="control-hint" style={{ color: "var(--status-danger)" }}>
                {codeError}
              </div>
            )}
          </div>

          <div className="settings-block">
            <div className="settings-row">
              <div>
                <div className="control-label">Automatically check for updates</div>
                <div className="control-hint">
                  Checks GitHub for new releases on launch. Nothing downloads or installs until you choose Update now.
                </div>
              </div>
              <button
                type="button"
                role="switch"
                aria-checked={autoCheckUpdates}
                aria-label="Automatically check for updates"
                className="switch"
                onClick={() => onToggleAutoCheckUpdates(!autoCheckUpdates)}
              />
            </div>
            <div className="settings-row" style={{ paddingTop: 4 }}>
              <span className="control-hint">{updateStatus}</span>
              <button
                type="button"
                className="icon-btn"
                disabled={updateChecking}
                onClick={onCheckUpdatesNow}
              >
                <RefreshCw size={13} aria-hidden="true" />
                <span>{updateChecking ? "Checking..." : "Check for updates"}</span>
              </button>
            </div>
          </div>

          <div className="list-row">
            <div>
              <div className="control-label">Diagnostics</div>
              <div className="control-hint">
                Copies version, VPK slots, and gameinfo SearchPaths with usernames removed.
              </div>
            </div>
            <button type="button" className="icon-btn" onClick={onCopyDebugInfo}>
              <Copy size={14} aria-hidden="true" />
              <span>Copy debug info</span>
            </button>
          </div>

          <div className="control-hint">
            CustomLock+ v{APP_VERSION} · MIT open source. Builds standard Source 2 VPK files only and never injects DLLs or edits game memory.
          </div>
        </div>
        <div className="modal-foot">
          <button type="button" className="btn" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>
  );
};
