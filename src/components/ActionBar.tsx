import React from "react";
import { Check, Clock, Download, History, Trash2, X } from "lucide-react";
import { StagedOperation } from "../state/types";

interface ActionBarProps {
  pendingCount: number;
  enabledCount: number;
  managedVpkName: string | null;
  validInstall: boolean;
  deadlockRunning: boolean;
  stagedOp: StagedOperation | null;
  busyLabel: string | null;
  historyCount: number;
  onRestore: () => void;
  onRemoveAll: () => void;
  onExportAll: () => void;
  onApply: () => void;
  onCancelStaged: () => void;
}

export const ActionBar: React.FC<ActionBarProps> = ({
  pendingCount,
  enabledCount,
  managedVpkName,
  validInstall,
  deadlockRunning,
  stagedOp,
  busyLabel,
  historyCount,
  onRestore,
  onRemoveAll,
  onExportAll,
  onApply,
  onCancelStaged,
}) => {
  return (
    <footer className="actionbar">
      <div className="actionbar-status">
        {busyLabel ? (
          <span className="status-primary status-pending">{busyLabel}</span>
        ) : stagedOp ? (
          <>
            <span className="status-primary status-pending staged-badge">
              <Clock size={14} strokeWidth={2} aria-hidden="true" />
              <span>Staged for next launch</span>
            </span>
            <span className="status-secondary">
              Applies automatically when Deadlock closes
            </span>
            <button
              type="button"
              className="staged-cancel-btn"
              onClick={onCancelStaged}
            >
              <X size={13} strokeWidth={2} aria-hidden="true" />
              <span>Cancel</span>
            </button>
          </>
        ) : pendingCount > 0 ? (
          <>
            <span className="status-primary status-pending mono">
              {pendingCount} pending {pendingCount === 1 ? "change" : "changes"}
            </span>
            <span className="status-secondary">
              {deadlockRunning
                ? "Deadlock is running. Changes will stage and swap in when it closes."
                : "Review before writing to Deadlock."}
            </span>
          </>
        ) : (
          <>
            <span className="status-primary">All changes applied</span>
            <span className="status-secondary mono">
              {enabledCount} active{managedVpkName ? ` in ${managedVpkName}` : ""}
            </span>
          </>
        )}
      </div>

      <div className="actionbar-buttons">
        <button
          type="button"
          className="btn"
          disabled={Boolean(busyLabel) || !validInstall || historyCount === 0}
          onClick={onRestore}
        >
          <History size={15} strokeWidth={1.75} aria-hidden="true" />
          <span>Restore</span>
        </button>

        <button
          type="button"
          className="btn btn-danger"
          disabled={Boolean(busyLabel) || !validInstall || !managedVpkName}
          onClick={onRemoveAll}
        >
          <Trash2 size={15} strokeWidth={1.75} aria-hidden="true" />
          <span>Remove all</span>
        </button>

        <button
          type="button"
          className="btn"
          disabled={Boolean(busyLabel) || !validInstall || enabledCount === 0}
          onClick={onExportAll}
        >
          <Download size={15} strokeWidth={1.75} aria-hidden="true" />
          <span>Export VPK</span>
        </button>

        <button
          type="button"
          className="btn btn-primary"
          disabled={Boolean(busyLabel) || !validInstall || pendingCount === 0}
          onClick={onApply}
        >
          {deadlockRunning ? (
            <Clock size={15} strokeWidth={2.1} aria-hidden="true" />
          ) : (
            <Check size={15} strokeWidth={2.25} aria-hidden="true" />
          )}
          <span>{deadlockRunning ? "Stage changes" : "Apply"}</span>
        </button>
      </div>
    </footer>
  );
};
