import React from "react";
import { FolderOpen, RotateCcw, Upload, Download, X } from "lucide-react";
import {
  ConflictEntry,
  DisabledModInfo,
  HistoryEntry,
  ModConfig,
  ReviewPlan,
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
  onClose: () => void;
  onPickFolder: () => void;
  onImportProfile: (cfg: ModConfig) => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  deadlockDir,
  addonsMounted,
  managedVpkName,
  config,
  onClose,
  onPickFolder,
  onImportProfile,
}) => {
  const handleExportJson = () => {
    const blob = new Blob([JSON.stringify(config, null, 2)], {
      type: "application/json",
    });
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
        const parsed = JSON.parse(String(reader.result)) as ModConfig;
        if (parsed && parsed.heroColor && parsed.hitSounds) {
          onImportProfile(parsed);
          onClose();
        }
      } catch {
        // ignore invalid file
      }
    };
    reader.readAsText(file);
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
                  ? "gameinfo.gi mounts citadel/addons."
                  : "gameinfo.gi will mount citadel/addons automatically on Apply."}
              </div>
            </div>
            <span className="mono control-hint">
              {managedVpkName ?? "No VPK installed"}
            </span>
          </div>

          <div className="list-row">
            <div>
              <div className="control-label">Shareable profile</div>
              <div className="control-hint">
                Save or load your full color and sound setup as a JSON file.
              </div>
            </div>
            <div style={{ display: "flex", gap: 8 }}>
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
          </div>

          <div className="control-hint">
            CustomLock+ is free, open-source software (MIT). It only builds standard Source 2 VPK files and never injects DLLs or edits game memory.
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
