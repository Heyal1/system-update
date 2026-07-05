import type { TaskState } from "../types";
import { ProgressRing } from "./ProgressRing";

interface Props {
  state: TaskState;
  accent: string;
}

/** Live activity feed shown inside a task card while it runs (or after). */
export function ActivityView({ state, accent }: Props) {
  const { status, phase, items, overallPercent, overallDetail, summary } = state;
  const showRing = status === "running";

  return (
    <div className="activity">
      {(showRing || phase || overallDetail) && (
        <div className="activity-head">
          {showRing && <ProgressRing percent={overallPercent} accent={accent} />}
          <div className="activity-phase">
            {phase && <span className="phase-label shimmer">{phase}…</span>}
            {overallDetail && <span className="phase-detail">{overallDetail}</span>}
          </div>
        </div>
      )}

      {items.length > 0 && (
        <ul className="feed">
          {items.map((item) => (
            <li className="feed-item" key={item.name}>
              <div className="feed-item-main">
                <span className="feed-name">{item.name}</span>
                {item.currentVersion && item.newVersion && (
                  <span className="feed-versions">
                    {item.currentVersion} <span className="feed-arrow">→</span>{" "}
                    {item.newVersion}
                  </span>
                )}
                {item.id && <span className="feed-id">{item.id}</span>}
              </div>
              {item.percent != null && (
                <div className="feed-bar">
                  <div
                    className="feed-bar-fill"
                    style={{
                      width: `${Math.min(item.percent, 100)}%`,
                      background: accent,
                    }}
                  />
                </div>
              )}
            </li>
          ))}
        </ul>
      )}

      {summary && status !== "running" && (
        <p className={`summary ${status === "error" ? "summary-error" : ""}`}>
          {summary}
        </p>
      )}
    </div>
  );
}
