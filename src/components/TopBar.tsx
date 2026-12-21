import React from "react";
import { AlertTriangle, Download, FolderOpen, Play, Settings } from "lucide-react";
import { ConflictEntry } from "../state/types";

interface TopBarProps {
  deadlockDir: string | null;
  validInstall: boolean;
  deadlockRunning: boolean;
  conflicts: ConflictEntry[];
  updateReminderVersion: string | null;
  onPickFolder: () => void;
  onLaunchDeadlock: () => void;
  onReopenUpdateNotice: () => void;
  onOpenConflicts: () => void;
  onOpenSettings: () => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  deadlockDir,
  validInstall,
  deadlockRunning,
  conflicts,
  updateReminderVersion,
  onPickFolder,
  onLaunchDeadlock,
  onReopenUpdateNotice,
  onOpenConflicts,
  onOpenSettings,
}) => {
  const uniqueConflictVpks = new Set(conflicts.map((c) => c.vpkName)).size;

  return (
    <header className="topbar">
      <div className="brand">
        <svg
          className="brand-mark"
          viewBox="0 0 32 32"
          fill="none"
          aria-hidden="true"
        >
          <rect
            x="1"
            y="1"
            width="30"
            height="30"
            rx="7"
            fill="#121110"
            stroke="#3c3630"
            strokeWidth="1.5"
          />
          <path
            d="M23.5 9.8A9.5 9.5 0 1 0 23.5 22.2"
            stroke="#f2ede4"
            strokeWidth="2.4"
            strokeLinecap="round"
          />
          <circle cx="16" cy="16" r="1.8" fill="#d4a259" />
          <path
            d="M20.5 16h6.5M23.75 12.75v6.5"
            stroke="#d4a259"
            strokeWidth="2"
            strokeLinecap="round"
          />
        </svg>
        <span className="brand-name">
          CustomLock<span className="brand-plus">+</span>
        </span>
      </div>

      <div className="topbar-meta">
        {updateReminderVersion && (
          <button
            type="button"
            className="update-reminder-btn"
            onClick={onReopenUpdateNotice}
            title={`Reopen CustomLock+ ${updateReminderVersion} update banner`}
          >
            <Download size={13} strokeWidth={2} aria-hidden="true" />
            <span>Update available · {updateReminderVersion}</span>
          </button>
        )}

        {deadlockRunning ? (
          <span
            className="game-running-pill"
            title="Changes will be staged and applied automatically when Deadlock closes"
          >
            <span className="dot dot-warn" aria-hidden="true" />
            <span>Deadlock running</span>
          </span>
        ) : (
          validInstall && (
            <button
              type="button"
              className="launch-btn"
              onClick={onLaunchDeadlock}
              title="Launch Deadlock through Steam"
            >
              <Play size={13} strokeWidth={2.2} aria-hidden="true" />
              <span>Launch Deadlock</span>
            </button>
          )
        )}

        <button
          type="button"
          className="install-pill"
          onClick={onPickFolder}
          title={deadlockDir ?? "Choose Deadlock Steam folder"}
        >
          <span
            className={`dot ${validInstall ? "dot-ok" : "dot-warn"}`}
            aria-hidden="true"
          />
          <FolderOpen size={14} strokeWidth={1.75} aria-hidden="true" />
          <span className="install-pill-path">
            {validInstall && deadlockDir
              ? deadlockDir
              : "Locate Deadlock folder"}
          </span>
        </button>

        {uniqueConflictVpks > 0 && (
          <button
            type="button"
            className="conflict-btn"
            onClick={onOpenConflicts}
          >
            <AlertTriangle size={14} strokeWidth={1.75} aria-hidden="true" />
            <span>
              {uniqueConflictVpks}{" "}
              {uniqueConflictVpks === 1 ? "conflict" : "conflicts"}
            </span>
          </button>
        )}

        <button
          type="button"
          className="icon-btn"
          onClick={onOpenSettings}
          aria-label="Open settings"
        >
          <Settings size={15} strokeWidth={1.75} aria-hidden="true" />
          <span>Settings</span>
        </button>
      </div>
    </header>
  );
};
