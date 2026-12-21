import React, { useCallback, useEffect, useReducer, useRef } from "react";
import {
  applyMods,
  bootstrapState,
  cancelStagedApply,
  checkForUpdates,
  exportVpk,
  getDeadlockStatus,
  getDebugInfo,
  getPreviewAssets,
  installUpdate,
  launchDeadlock,
  listenDeadlockEvents,
  listenUpdateProgress,
  openReleasesPage,
  pickCustomAudioFile,
  pickDeadlockFolder,
  pickExportVpkPath,
  previewSound,
  prioritizeCustomLock,
  remountAddons,
  removeAllMods,
  resolveConflict,
  restoreDisabledMod,
  restoreHistoryEntry,
  reviewChanges,
  setAutoCheckUpdates,
} from "./api";
import { ActionBar } from "./components/ActionBar";
import { Inspector } from "./components/Inspector";
import { ModRail } from "./components/ModRail";
import {
  ConflictModal,
  RestoreModal,
  ReviewModal,
  SettingsModal,
} from "./components/Overlays";
import { TopBar } from "./components/TopBar";
import { UpdateNotice } from "./components/UpdateNotice";
import {
  appReducer,
  countEnabledMods,
  countPendingChanges,
  INITIAL_STATE,
} from "./state/reducer";
import { ModId } from "./state/types";

export const App: React.FC = () => {
  const [state, dispatch] = useReducer(appReducer, INITIAL_STATE);
  const audioRef = useRef<HTMLAudioElement | null>(null);
  const loadedAssetsDirRef = useRef<string | null>(null);
  const initialUpdateCheckedRef = useRef(false);

  const runUpdateCheck = useCallback(async (manual: boolean) => {
    dispatch({ type: "UPDATE_CHECK_START", manual });
    const result = await checkForUpdates();
    dispatch({ type: "UPDATE_CHECK_DONE", result, manual });
    if (manual && result.status === "available" && result.update) {
      dispatch({ type: "SET_DRAWER", drawer: "none" });
    }
  }, []);

  const loadBootstrap = useCallback(
    async (overrideDir?: string, preserveDraft = false) => {
      try {
        const data = await bootstrapState(overrideDir);
        dispatch({ type: "LOADED", payload: data, preserveDraft });
      } catch (err) {
        dispatch({ type: "SET_ERROR", message: String(err) });
      }
    },
    []
  );

  useEffect(() => {
    void loadBootstrap();
  }, [loadBootstrap]);

  // Run one background metadata-only update check shortly after launch if enabled
  const autoCheckUpdates = state.bootstrap?.autoCheckUpdates;
  useEffect(() => {
    if (initialUpdateCheckedRef.current || autoCheckUpdates === undefined) return;
    initialUpdateCheckedRef.current = true;
    if (!autoCheckUpdates) return;
    const id = window.setTimeout(() => {
      void runUpdateCheck(false);
    }, 1200);
    return () => window.clearTimeout(id);
  }, [autoCheckUpdates, runUpdateCheck]);

  // Subscribe to Rust download / SHA-256 verification progress events
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void listenUpdateProgress((progress) => {
      dispatch({ type: "UPDATE_PROGRESS", progress });
    }).then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, []);

  // Load real Deadlock visual assets asynchronously from pak01_dir.vpk once install path is known
  const deadlockDir = state.bootstrap?.deadlockDir ?? null;
  const validInstall = state.bootstrap?.validInstall ?? false;

  useEffect(() => {
    if (!validInstall || !deadlockDir) {
      loadedAssetsDirRef.current = null;
      dispatch({ type: "SET_PREVIEW_ASSETS", assets: null });
      return;
    }
    if (loadedAssetsDirRef.current === deadlockDir && state.previewAssets) {
      return;
    }
    let cancelled = false;
    loadedAssetsDirRef.current = deadlockDir;
    dispatch({ type: "SET_PREVIEW_LOADING", loading: true });
    void getPreviewAssets(deadlockDir)
      .then((assets) => {
        if (!cancelled) {
          dispatch({ type: "SET_PREVIEW_ASSETS", assets });
        }
      })
      .catch(() => {
        if (!cancelled) {
          dispatch({ type: "SET_PREVIEW_ASSETS", assets: null });
        }
      });
    return () => {
      cancelled = true;
    };
  }, [validInstall, deadlockDir]);

  // Subscribe to OS-level Deadlock exit & staged-commit events (zero polling)
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void listenDeadlockEvents({
      onStagedCommitted: (op) => {
        void loadBootstrap(deadlockDir ?? undefined, false);
        dispatch({
          type: "SET_TOAST",
          message: `Deadlock closed. ${op.summary} installed into ${op.targetVpkName}.`,
        });
      },
      onStagedError: (err) => {
        dispatch({
          type: "SET_ERROR",
          message: `Could not apply staged mods on exit: ${err}`,
        });
      },
      onExited: () => {
        dispatch({
          type: "SET_DEADLOCK_STATUS",
          running: false,
          staged: null,
        });
      },
    }).then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, [deadlockDir, loadBootstrap]);

  // Refresh Deadlock running status whenever the window regains focus
  useEffect(() => {
    const onFocus = () => {
      void getDeadlockStatus(deadlockDir).then((status) => {
        dispatch({
          type: "SET_DEADLOCK_STATUS",
          running: status.running,
          staged: status.staged,
          addonsMounted: status.addonsMounted,
        });
        if (status.committedSummary) {
          void loadBootstrap(deadlockDir ?? undefined, false);
          dispatch({
            type: "SET_TOAST",
            message: `Applied staged changes: ${status.committedSummary}.`,
          });
        }
      });
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, [deadlockDir, loadBootstrap]);

  useEffect(() => {
    if (!state.toast) return;
    const id = window.setTimeout(
      () => dispatch({ type: "SET_TOAST", message: null }),
      4200
    );
    return () => window.clearTimeout(id);
  }, [state.toast]);

  const handlePickFolder = async () => {
    const picked = await pickDeadlockFolder();
    if (!picked) return;
    loadedAssetsDirRef.current = null;
    dispatch({ type: "SET_BUSY", label: "Scanning Deadlock folder..." });
    await loadBootstrap(picked);
  };

  const handleLaunchDeadlock = async () => {
    try {
      await launchDeadlock();
      dispatch({ type: "SET_TOAST", message: "Launching Deadlock via Steam..." });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleOpenReleases = async (url?: string) => {
    try {
      await openReleasesPage(url);
    } catch (err) {
      dispatch({
        type: "UPDATE_INSTALL_BLOCKED",
        message: "Could not open release notes. Your installed CustomLock+ is unchanged.",
        isError: true,
      });
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleToggleAutoCheckUpdates = async (enabled: boolean) => {
    const saved = await setAutoCheckUpdates(enabled);
    dispatch({ type: "SET_AUTO_CHECK_UPDATES", enabled: saved });
  };

  const handleUpdateNow = async () => {
    const avail = state.update.available;
    if (!avail || state.update.installing) return;

    // Explicit safety guards (never queue a surprise restart or discard draft changes)
    if (state.busyLabel) {
      dispatch({
        type: "UPDATE_INSTALL_BLOCKED",
        message: "Finish the active build first, then click Update now. CustomLock+ will stay open.",
      });
      return;
    }
    if (countPendingChanges(state.draft, state.installed) > 0) {
      dispatch({
        type: "UPDATE_INSTALL_BLOCKED",
        message: "Apply or discard your pending changes first, then click Update now. CustomLock+ will stay open.",
      });
      return;
    }
    if (state.stagedOp) {
      dispatch({
        type: "UPDATE_INSTALL_BLOCKED",
        message: "Close Deadlock so your staged VPK finishes applying, then click Update now. CustomLock+ will stay open.",
      });
      return;
    }

    dispatch({ type: "UPDATE_INSTALL_START" });
    try {
      await installUpdate(avail);
    } catch (err) {
      dispatch({
        type: "UPDATE_INSTALL_BLOCKED",
        message: `Update could not start: ${err}. Click Update now to retry.`,
        isError: true,
      });
    }
  };

  const handleRemountAddons = async () => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: "Re-enabling addons in gameinfo.gi..." });
    try {
      const next = await remountAddons(deadlockDir);
      dispatch({ type: "LOADED", payload: next, preserveDraft: true });
      dispatch({
        type: "SET_TOAST",
        message: "Re-enabled citadel/addons in gameinfo.gi. Restart Deadlock if it is running.",
      });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleCopyDebugInfo = async () => {
    try {
      const text = await getDebugInfo(deadlockDir);
      await navigator.clipboard.writeText(text);
      dispatch({
        type: "SET_TOAST",
        message: "Copied redacted debug info to clipboard.",
      });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: `Could not copy debug info: ${err}` });
    }
  };

  const handleCancelStaged = async () => {
    if (!deadlockDir) return;
    try {
      await cancelStagedApply(deadlockDir);
      dispatch({ type: "CLEAR_STAGED", toast: "Canceled staged changes." });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleOpenReview = async () => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: "Checking files..." });
    try {
      const plan = await reviewChanges(deadlockDir, state.draft);
      dispatch({ type: "OPEN_REVIEW", plan });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleConfirmApply = async () => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: "Building VPK..." });
    try {
      const res = await applyMods(deadlockDir, state.draft);
      const toast = res.staged
        ? "Staged changes. They will apply automatically when Deadlock closes."
        : res.vpkName
          ? `Installed ${res.filesWritten} files into ${res.vpkName}.`
          : "Removed CustomLock+ VPK from Deadlock.";
      dispatch({ type: "APPLIED", result: res, toast });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleRemoveAll = async () => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: "Removing CustomLock+ mods..." });
    try {
      const res = await removeAllMods(deadlockDir);
      dispatch({
        type: "APPLIED",
        result: res,
        toast: res.staged
          ? "Staged removal. CustomLock+ mods will be removed when Deadlock closes."
          : "All CustomLock+ mods removed. Use Restore to undo.",
      });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleExportVpk = async (modId: ModId | null) => {
    if (!deadlockDir) return;
    const defaultName = modId ? `customlock_${modId}_dir.vpk` : "pak99_dir.vpk";
    const dest = await pickExportVpkPath(defaultName);
    if (!dest) return;
    dispatch({ type: "SET_BUSY", label: "Exporting standalone VPK..." });
    try {
      const count = await exportVpk(deadlockDir, state.draft, modId, dest);
      dispatch({ type: "SET_BUSY", label: null });
      dispatch({
        type: "SET_TOAST",
        message: `Exported ${count} files to ${dest}.`,
      });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handlePrioritizeCustomLock = async () => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: "Moving CustomLock+ to pak01_dir.vpk..." });
    try {
      const next = await prioritizeCustomLock(deadlockDir);
      dispatch({ type: "LOADED", payload: next });
      dispatch({
        type: "SET_TOAST",
        message: "CustomLock+ is now pak01_dir.vpk (highest priority). Other mods were kept intact.",
      });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleDisableConflict = async (vpkName: string) => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: `Moving ${vpkName} aside...` });
    try {
      const next = await resolveConflict(deadlockDir, vpkName);
      dispatch({ type: "LOADED", payload: next });
      dispatch({
        type: "SET_TOAST",
        message: `Moved ${vpkName} to addons_disabled.`,
      });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleRestoreDisabled = async (vpkName: string) => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: `Restoring ${vpkName}...` });
    try {
      const next = await restoreDisabledMod(deadlockDir, vpkName);
      dispatch({ type: "LOADED", payload: next });
      dispatch({ type: "SET_TOAST", message: `Restored ${vpkName} to addons.` });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handleRestoreHistory = async (snapshotId: string) => {
    if (!deadlockDir) return;
    dispatch({ type: "SET_BUSY", label: "Restoring snapshot..." });
    try {
      const next = await restoreHistoryEntry(deadlockDir, snapshotId);
      dispatch({ type: "LOADED", payload: next });
      dispatch({ type: "SET_DRAWER", drawer: "none" });
      dispatch({ type: "SET_TOAST", message: "Restored previous mod state." });
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: String(err) });
    }
  };

  const handlePlaySound = async (
    category: string,
    presetId: string,
    isHeadshot?: boolean,
    customPath?: string | null
  ) => {
    try {
      const res = await previewSound(category, presetId, isHeadshot, customPath);
      if (res?.wavBase64) {
        if (!audioRef.current) audioRef.current = new Audio();
        audioRef.current.src = `data:audio/wav;base64,${res.wavBase64}`;
        audioRef.current.currentTime = 0;
        await audioRef.current.play();
        return;
      }
      // Browser dev fallback tone
      const ctx = new AudioContext();
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = isHeadshot ? "triangle" : "sine";
      osc.frequency.setValueAtTime(isHeadshot ? 1320 : 660, ctx.currentTime);
      gain.gain.setValueAtTime(0.18, ctx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.001, ctx.currentTime + 0.14);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start();
      osc.stop(ctx.currentTime + 0.15);
    } catch (err) {
      dispatch({ type: "SET_ERROR", message: `Audio preview failed: ${err}` });
    }
  };

  const handlePickAudio = async (onPicked: (path: string) => void) => {
    const path = await pickCustomAudioFile();
    if (path) onPicked(path);
  };

  const pendingCount = countPendingChanges(state.draft, state.installed);
  const enabledCount = countEnabledMods(state.draft);

  return (
    <div className="app-shell">
      <TopBar
        deadlockDir={deadlockDir}
        validInstall={validInstall}
        deadlockRunning={state.deadlockRunning}
        conflicts={state.bootstrap?.conflicts ?? []}
        updateReminderVersion={
          state.update.available && state.update.dismissed
            ? state.update.available.version
            : null
        }
        onPickFolder={() => void handlePickFolder()}
        onLaunchDeadlock={() => void handleLaunchDeadlock()}
        onReopenUpdateNotice={() => dispatch({ type: "UPDATE_REOPEN" })}
        onOpenConflicts={() => dispatch({ type: "SET_DRAWER", drawer: "conflicts" })}
        onOpenSettings={() => dispatch({ type: "SET_DRAWER", drawer: "settings" })}
      />

      <div className="app-content-slot">
        {state.update.available && !state.update.dismissed && (
          <UpdateNotice
            update={state.update.available}
            detail={state.update.detail}
            installing={state.update.installing}
            error={state.update.error}
            notesOpen={state.update.notesOpen}
            onLater={() => dispatch({ type: "UPDATE_LATER" })}
            onToggleNotes={() => dispatch({ type: "UPDATE_TOGGLE_NOTES" })}
            onOpenFullNotes={() =>
              void handleOpenReleases(state.update.available?.notesUrl)
            }
            onUpdateNow={() => void handleUpdateNow()}
          />
        )}

      {state.loading || !state.bootstrap ? (
        <div
          style={{
            display: "flex",
            flex: 1,
            alignItems: "center",
            justifyContent: "center",
            color: "var(--ink-secondary)",
          }}
        >
          Scanning Deadlock installation...
        </div>
      ) : (
        <div className="workbench">
          <ModRail
            config={state.draft}
            bootstrap={state.bootstrap}
            selectedMod={state.selectedMod}
            conflicts={state.bootstrap.conflicts}
            onSelect={(id) => dispatch({ type: "SELECT_MOD", modId: id })}
            onToggle={(id) => dispatch({ type: "TOGGLE_MOD", modId: id })}
          />

          <div style={{ display: "flex", flexDirection: "column", minHeight: 0, minWidth: 0 }}>
            {validInstall &&
              state.bootstrap.managedVpkName &&
              !state.bootstrap.addonsMounted && (
                <div style={{ padding: "12px 32px 0" }}>
                  <div className="remount-banner" role="status">
                    <span>
                      Deadlock updated and reset <span className="mono">gameinfo.gi</span> — your mods are still saved in{" "}
                      <span className="mono">{state.bootstrap.managedVpkName}</span>.
                    </span>
                    <button
                      type="button"
                      className="btn btn-primary"
                      disabled={Boolean(state.busyLabel)}
                      onClick={() => void handleRemountAddons()}
                    >
                      Re-enable mods
                    </button>
                  </div>
                </div>
              )}

            {state.error && (
              <div style={{ padding: "12px 32px 0" }}>
                <div className="error-banner" role="alert">
                  <span>{state.error}</span>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => dispatch({ type: "SET_ERROR", message: null })}
                  >
                    Dismiss
                  </button>
                </div>
              </div>
            )}

            <Inspector
              selectedMod={state.selectedMod}
              config={state.draft}
              bootstrap={state.bootstrap}
              previewAssets={state.previewAssets}
              previewLoading={state.previewLoading}
              onUpdate={(updater) => dispatch({ type: "UPDATE_DRAFT", updater })}
              onToggle={(id) => dispatch({ type: "TOGGLE_MOD", modId: id })}
              onExportSingle={(id) => void handleExportVpk(id)}
              onPlaySound={(cat, pid, head, cp) =>
                void handlePlaySound(cat, pid, head, cp)
              }
              onPickAudio={(cb) => void handlePickAudio(cb)}
            />
          </div>
        </div>
      )}
      </div>

      <ActionBar
        pendingCount={pendingCount}
        enabledCount={enabledCount}
        managedVpkName={state.bootstrap?.managedVpkName ?? null}
        validInstall={validInstall}
        deadlockRunning={state.deadlockRunning}
        stagedOp={state.stagedOp}
        busyLabel={state.busyLabel}
        historyCount={state.bootstrap?.history.length ?? 0}
        onRestore={() => dispatch({ type: "SET_DRAWER", drawer: "restore" })}
        onRemoveAll={() => void handleRemoveAll()}
        onExportAll={() => void handleExportVpk(null)}
        onApply={() => void handleOpenReview()}
        onCancelStaged={() => void handleCancelStaged()}
      />

      {state.activeDrawer === "review" && state.reviewPlan && (
        <ReviewModal
          plan={state.reviewPlan}
          busy={Boolean(state.busyLabel)}
          onCancel={() => dispatch({ type: "SET_DRAWER", drawer: "none" })}
          onConfirm={() => void handleConfirmApply()}
        />
      )}

      {state.activeDrawer === "restore" && state.bootstrap && (
        <RestoreModal
          history={state.bootstrap.history}
          busy={Boolean(state.busyLabel)}
          onClose={() => dispatch({ type: "SET_DRAWER", drawer: "none" })}
          onRestore={(id) => void handleRestoreHistory(id)}
        />
      )}

      {state.activeDrawer === "conflicts" && state.bootstrap && (
        <ConflictModal
          conflicts={state.bootstrap.conflicts}
          disabledMods={state.bootstrap.disabledMods}
          managedVpkName={state.bootstrap.managedVpkName}
          busy={Boolean(state.busyLabel)}
          onClose={() => dispatch({ type: "SET_DRAWER", drawer: "none" })}
          onPrioritize={() => void handlePrioritizeCustomLock()}
          onDisableVpk={(v) => void handleDisableConflict(v)}
          onRestoreDisabled={(v) => void handleRestoreDisabled(v)}
        />
      )}

      {state.activeDrawer === "settings" && state.bootstrap && (
        <SettingsModal
          deadlockDir={deadlockDir}
          addonsMounted={state.bootstrap.addonsMounted}
          managedVpkName={state.bootstrap.managedVpkName}
          config={state.draft}
          autoCheckUpdates={state.update.autoCheck}
          updateChecking={state.update.checking}
          updateStatus={state.update.settingsStatus}
          onClose={() => dispatch({ type: "SET_DRAWER", drawer: "none" })}
          onPickFolder={() => void handlePickFolder()}
          onImportProfile={(cfg, toast) =>
            dispatch({ type: "IMPORT_PROFILE", config: cfg, toast })
          }
          onToggleAutoCheckUpdates={(enabled) =>
            void handleToggleAutoCheckUpdates(enabled)
          }
          onCheckUpdatesNow={() => void runUpdateCheck(true)}
          onCopyDebugInfo={() => void handleCopyDebugInfo()}
          onToast={(message) => dispatch({ type: "SET_TOAST", message })}
        />
      )}

      {state.toast && (
        <div className="toast-banner" role="status">
          {state.toast}
        </div>
      )}
    </div>
  );
};
