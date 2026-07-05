import type { TaskMeta, TaskState } from "../types";
import { ActivityView } from "./ActivityView";
import { StatusBadge } from "./StatusBadge";

interface Props {
  meta: TaskMeta;
  state: TaskState;
  busy: boolean;
  onRun: () => void;
}

const ICONS: Record<string, string> = {
  store: "M4 7h16l-1.5 12.5a2 2 0 0 1-2 1.5h-9a2 2 0 0 1-2-1.5L4 7Zm4 0V6a4 4 0 0 1 8 0v1",
  winget: "M4 17l6-5-6-5m8 10h8",
  windowsUpdate:
    "M12 3v3m0 12v3m9-9h-3M6 12H3m14.3-6.3-2.1 2.1M8.8 15.2l-2.1 2.1m0-10.6 2.1 2.1m6.4 6.4 2.1 2.1",
};

export function TaskCard({ meta, state, busy, onRun }: Props) {
  const active =
    state.status !== "idle" || state.items.length > 0 || state.summary != null;

  return (
    <section
      className={`card glass ${state.status === "running" ? "card-running" : ""}`}
      style={{ "--card-accent": meta.accent } as React.CSSProperties}
    >
      <header className="card-head">
        <span className="card-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
            <path d={ICONS[meta.id]} />
          </svg>
        </span>
        <div className="card-title">
          <h2>{meta.title}</h2>
          <p>{meta.description}</p>
        </div>
        <StatusBadge status={state.status} />
        <button
          className="btn btn-glass"
          onClick={onRun}
          disabled={busy}
        >
          {state.status === "running" ? "Running…" : "Run"}
        </button>
      </header>

      {active && <ActivityView state={state} accent={meta.accent} />}
    </section>
  );
}
