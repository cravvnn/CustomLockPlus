import {
  APP_VERSION,
  AppBootstrap,
  ApplyResult,
  AvailableUpdate,
  DEFAULT_CONFIG,
  ModConfig,
  ModId,
  PreviewAssets,
  ReviewPlan,
  StagedOperation,
  UpdateCheckResult,
  UpdateProgress,
} from "./types";

export interface UpdateState {
  autoCheck: boolean;
  checking: boolean;
  installing: boolean;
  available: AvailableUpdate | null;
  dismissed: boolean;
  notesOpen: boolean;
  detail: string;
  error: boolean;
  settingsStatus: string;
}

export interface AppState {
  loading: boolean;
  busyLabel: string | null;
  error: string | null;
  toast: string | null;
  bootstrap: AppBootstrap | null;
  previewAssets: PreviewAssets | null;
  previewLoading: boolean;
  deadlockRunning: boolean;
  stagedOp: StagedOperation | null;
  draft: ModConfig;
  installed: ModConfig;
  selectedMod: ModId;
  activeDrawer: "none" | "review" | "restore" | "conflicts" | "settings";
  reviewPlan: ReviewPlan | null;
  update: UpdateState;
}

export type AppAction =
  | { type: "LOADED"; payload: AppBootstrap; preserveDraft?: boolean }
  | { type: "SET_PREVIEW_LOADING"; loading: boolean }
  | { type: "SET_PREVIEW_ASSETS"; assets: PreviewAssets | null }
  | {
      type: "SET_DEADLOCK_STATUS";
      running: boolean;
      staged: StagedOperation | null;
      addonsMounted?: boolean | null;
    }
  | { type: "UPDATE_CHECK_START"; manual: boolean }
  | { type: "UPDATE_CHECK_DONE"; result: UpdateCheckResult; manual: boolean }
  | { type: "UPDATE_LATER" }
  | { type: "UPDATE_REOPEN" }
  | { type: "UPDATE_TOGGLE_NOTES" }
  | { type: "UPDATE_INSTALL_START" }
  | { type: "UPDATE_PROGRESS"; progress: UpdateProgress }
  | { type: "UPDATE_INSTALL_BLOCKED"; message: string; isError?: boolean }
  | { type: "SET_AUTO_CHECK_UPDATES"; enabled: boolean }
  | { type: "SET_BUSY"; label: string | null }
  | { type: "SET_ERROR"; message: string | null }
  | { type: "SET_TOAST"; message: string | null }
  | { type: "SELECT_MOD"; modId: ModId }
  | { type: "UPDATE_DRAFT"; updater: (prev: ModConfig) => ModConfig }
  | { type: "TOGGLE_MOD"; modId: ModId }
  | { type: "OPEN_REVIEW"; plan: ReviewPlan }
  | { type: "SET_DRAWER"; drawer: AppState["activeDrawer"] }
  | { type: "APPLIED"; result: ApplyResult; toast: string }
  | { type: "CLEAR_STAGED"; toast?: string }
  | { type: "IMPORT_PROFILE"; config: ModConfig; toast?: string };

const INITIAL_UPDATE_STATE: UpdateState = {
  autoCheck: true,
  checking: false,
  installing: false,
  available: null,
  dismissed: false,
  notesOpen: false,
  detail: `Installed: ${APP_VERSION}. Download and install only when you click Update now.`,
  error: false,
  settingsStatus: "Nothing downloads or installs until you choose Update now.",
};

export const INITIAL_STATE: AppState = {
  loading: true,
  busyLabel: null,
  error: null,
  toast: null,
  bootstrap: null,
  previewAssets: null,
  previewLoading: false,
  deadlockRunning: false,
  stagedOp: null,
  draft: DEFAULT_CONFIG,
  installed: DEFAULT_CONFIG,
  selectedMod: "heroColor",
  activeDrawer: "none",
  reviewPlan: null,
  update: INITIAL_UPDATE_STATE,
};

export function appReducer(state: AppState, action: AppAction): AppState {
  switch (action.type) {
    case "LOADED":
      return {
        ...state,
        loading: false,
        busyLabel: null,
        error: null,
        bootstrap: action.payload,
        deadlockRunning: action.payload.deadlockRunning,
        stagedOp: action.payload.stagedOperation,
        draft: action.preserveDraft
          ? state.draft
          : structuredClone(action.payload.installedConfig),
        installed: structuredClone(action.payload.installedConfig),
        update: {
          ...state.update,
          autoCheck: action.payload.autoCheckUpdates,
        },
      };
    case "SET_PREVIEW_LOADING":
      return { ...state, previewLoading: action.loading };
    case "SET_PREVIEW_ASSETS":
      return { ...state, previewAssets: action.assets, previewLoading: false };
    case "SET_DEADLOCK_STATUS":
      return {
        ...state,
        deadlockRunning: action.running,
        stagedOp: action.staged,
        bootstrap:
          state.bootstrap && typeof action.addonsMounted === "boolean"
            ? { ...state.bootstrap, addonsMounted: action.addonsMounted }
            : state.bootstrap,
      };
    case "UPDATE_CHECK_START":
      return {
        ...state,
        update: {
          ...state.update,
          checking: true,
          settingsStatus: action.manual
            ? "Checking GitHub Releases..."
            : state.update.settingsStatus,
        },
      };
    case "UPDATE_CHECK_DONE": {
      const r = action.result;
      if (r.status === "available" && r.update) {
        const defaultDetail = r.update.canInstall
          ? `Installed: ${r.currentVersion}. Download and install only when you click Update now.`
          : `Installed: ${r.currentVersion}. Open the release page to download this update.`;
        return {
          ...state,
          update: {
            ...state.update,
            checking: false,
            available: r.update,
            dismissed: action.manual ? false : state.update.dismissed,
            detail: defaultDetail,
            error: false,
            settingsStatus: `CustomLock+ ${r.update.version} is available (installed: ${r.currentVersion}).`,
          },
        };
      }
      if (r.status === "up_to_date") {
        return {
          ...state,
          update: {
            ...state.update,
            checking: false,
            available: null,
            dismissed: false,
            notesOpen: false,
            error: false,
            settingsStatus: action.manual
              ? `You're up to date (v${r.currentVersion}).`
              : state.update.settingsStatus,
          },
        };
      }
      return {
        ...state,
        update: {
          ...state.update,
          checking: false,
          settingsStatus: action.manual
            ? r.message ?? "Could not check for updates. Your installed CustomLock+ is unchanged."
            : state.update.settingsStatus,
        },
      };
    }
    case "UPDATE_LATER":
      return {
        ...state,
        update: { ...state.update, dismissed: true, notesOpen: false },
      };
    case "UPDATE_REOPEN":
      return {
        ...state,
        update: { ...state.update, dismissed: false },
      };
    case "UPDATE_TOGGLE_NOTES":
      return {
        ...state,
        update: { ...state.update, notesOpen: !state.update.notesOpen },
      };
    case "UPDATE_INSTALL_START":
      return {
        ...state,
        update: {
          ...state.update,
          installing: true,
          error: false,
          detail: "Starting verified download...",
          settingsStatus: "Downloading and verifying update...",
        },
      };
    case "UPDATE_PROGRESS":
      return {
        ...state,
        update: {
          ...state.update,
          installing: true,
          error: false,
          detail: action.progress.message,
          settingsStatus: action.progress.message,
        },
      };
    case "UPDATE_INSTALL_BLOCKED":
      return {
        ...state,
        update: {
          ...state.update,
          installing: false,
          error: Boolean(action.isError),
          detail: action.message,
          settingsStatus: action.message,
        },
      };
    case "SET_AUTO_CHECK_UPDATES":
      return {
        ...state,
        update: { ...state.update, autoCheck: action.enabled },
        bootstrap: state.bootstrap
          ? { ...state.bootstrap, autoCheckUpdates: action.enabled }
          : null,
      };
    case "SET_BUSY":
      return {
        ...state,
        busyLabel: action.label,
        error: action.label ? null : state.error,
      };
    case "SET_ERROR":
      return { ...state, busyLabel: null, loading: false, error: action.message };
    case "SET_TOAST":
      return { ...state, toast: action.message };
    case "SELECT_MOD":
      return { ...state, selectedMod: action.modId };
    case "UPDATE_DRAFT":
      return { ...state, draft: action.updater(state.draft) };
    case "TOGGLE_MOD": {
      const next = structuredClone(state.draft);
      const section = next[action.modId] as { enabled: boolean };
      section.enabled = !section.enabled;
      return { ...state, draft: next };
    }
    case "OPEN_REVIEW":
      return {
        ...state,
        busyLabel: null,
        reviewPlan: action.plan,
        deadlockRunning: action.plan.deadlockRunning,
        activeDrawer: "review",
      };
    case "SET_DRAWER":
      return {
        ...state,
        activeDrawer: action.drawer,
        reviewPlan: action.drawer === "review" ? state.reviewPlan : null,
      };
    case "APPLIED":
      if (action.result.staged) {
        return {
          ...state,
          busyLabel: null,
          activeDrawer: "none",
          reviewPlan: null,
          deadlockRunning: true,
          stagedOp: action.result.stagedOperation,
          toast: action.toast,
          bootstrap: state.bootstrap
            ? {
                ...state.bootstrap,
                conflicts: action.result.conflicts,
                deadlockRunning: true,
                stagedOperation: action.result.stagedOperation,
              }
            : null,
        };
      }
      return {
        ...state,
        busyLabel: null,
        activeDrawer: "none",
        reviewPlan: null,
        stagedOp: null,
        installed: structuredClone(action.result.installedConfig),
        draft: structuredClone(action.result.installedConfig),
        toast: action.toast,
        bootstrap: state.bootstrap
          ? {
              ...state.bootstrap,
              managedVpkName: action.result.vpkName,
              addonsMounted:
                state.bootstrap.addonsMounted || action.result.gameinfoUpdated,
              history: action.result.history,
              conflicts: action.result.conflicts,
              installedConfig: action.result.installedConfig,
              stagedOperation: null,
            }
          : null,
      };
    case "CLEAR_STAGED":
      return {
        ...state,
        stagedOp: null,
        toast: action.toast ?? state.toast,
        bootstrap: state.bootstrap
          ? { ...state.bootstrap, stagedOperation: null }
          : null,
      };
    case "IMPORT_PROFILE":
      return {
        ...state,
        draft: structuredClone(action.config),
        toast: action.toast ?? "Loaded profile into draft. Review and apply when ready.",
      };
  }
}

export function countPendingChanges(draft: ModConfig, installed: ModConfig): number {
  const keys = Object.keys(draft) as ModId[];
  let changed = 0;
  for (const k of keys) {
    if (JSON.stringify(draft[k]) !== JSON.stringify(installed[k])) {
      changed += 1;
    }
  }
  return changed;
}

export function countEnabledMods(cfg: ModConfig): number {
  return (Object.keys(cfg) as ModId[]).filter((k) => cfg[k].enabled).length;
}
