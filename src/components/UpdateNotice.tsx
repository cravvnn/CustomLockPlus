import React from "react";
import { Download, ExternalLink } from "lucide-react";
import { AvailableUpdate } from "../state/types";

interface UpdateNoticeProps {
  update: AvailableUpdate;
  detail: string;
  installing: boolean;
  error: boolean;
  notesOpen: boolean;
  onLater: () => void;
  onToggleNotes: () => void;
  onOpenFullNotes: () => void;
  onUpdateNow: () => void;
}

/**
 * Update notice banner:
 * dark card with thin accent edge, download glyph badge, version title over muted/error detail,
 * Later (quiet) / What's changed (secondary) / Update now (primary) button hierarchy,
 * and an expandable two-column Release Highlights pane inside the same card.
 */
export const UpdateNotice: React.FC<UpdateNoticeProps> = ({
  update,
  detail,
  installing,
  error,
  notesOpen,
  onLater,
  onToggleNotes,
  onOpenFullNotes,
  onUpdateNow,
}) => {
  return (
    <div className="update-notice-wrap">
      <section
        className={`update-notice${error ? " update-notice-error" : ""}`}
        aria-label="Update available"
      >
        <div className="update-notice-bar">
          <div className="update-notice-badge" aria-hidden="true">
            <Download size={18} strokeWidth={1.75} />
          </div>

          <div className="update-notice-copy">
            <div className="update-notice-title">
              CustomLock+ {update.version} is available
            </div>
            <div
              className={`update-notice-detail${error ? " update-notice-detail-err" : ""}`}
            >
              {detail}
            </div>
          </div>

          <div className="update-notice-actions">
            <button
              type="button"
              className="update-btn update-btn-quiet"
              disabled={installing}
              onClick={onLater}
            >
              Later
            </button>
            <button
              type="button"
              className="update-btn update-btn-secondary"
              aria-expanded={notesOpen}
              onClick={onToggleNotes}
            >
              {notesOpen ? "Hide changes" : "What\u2019s changed"}
            </button>
            {update.canInstall ? (
              <button
                type="button"
                className="update-btn update-btn-primary"
                disabled={installing}
                onClick={onUpdateNow}
              >
                {installing ? "Downloading..." : "Update now"}
              </button>
            ) : (
              <button
                type="button"
                className="update-btn update-btn-primary"
                onClick={onOpenFullNotes}
              >
                Open release
              </button>
            )}
          </div>
        </div>

        <div
          className={`update-notes-collapse${notesOpen ? " open" : ""}`}
          aria-hidden={!notesOpen}
        >
          <div className="update-notes-inner">
            <div className="update-notes-pane">
              <div className="update-notes-head">
                <span className="update-notes-eyebrow">RELEASE HIGHLIGHTS</span>
                <button
                  type="button"
                  className="update-btn update-btn-secondary update-btn-sm"
                  tabIndex={notesOpen ? 0 : -1}
                  onClick={onOpenFullNotes}
                >
                  <span>Full release notes</span>
                  <ExternalLink size={12} strokeWidth={2} aria-hidden="true" />
                </button>
              </div>

              {update.highlights.length === 0 ? (
                <p className="update-notes-fallback">
                  Short notes aren&apos;t available for this release. You can still read
                  the full release notes.
                </p>
              ) : (
                <div className="update-notes-grid">
                  {update.highlights.map((note, idx) => (
                    <article className="update-note-card" key={`${note.title}-${idx}`}>
                      <h3 className="update-note-title">{note.title}</h3>
                      {note.before && (
                        <div className="update-note-row">
                          <span className="update-tag update-tag-before">Before:</span>
                          <span className="update-note-text update-note-text-muted">
                            {note.before}
                          </span>
                        </div>
                      )}
                      {note.after && (
                        <div className="update-note-row">
                          {note.before && (
                            <span className="update-tag update-tag-after">After:</span>
                          )}
                          <span className="update-note-text">{note.after}</span>
                        </div>
                      )}
                    </article>
                  ))}
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
    </div>
  );
};
