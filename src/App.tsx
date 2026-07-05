import { useCallback, useMemo, useState } from "react";
import { TASKS } from "./types";
import type { LogLine, TaskId } from "./types";
import { useUpdateTask } from "./hooks/useUpdateTask";
import { TaskCard } from "./components/TaskCard";
import { LogConsole } from "./components/LogConsole";

const MAX_LOG_LINES = 2000;

export default function App() {
  const [log, setLog] = useState<LogLine[]>([]);
  const [runningAll, setRunningAll] = useState(false);

  const onLine = useCallback((task: TaskId, text: string) => {
    setLog((prev) => {
      const next = [...prev, { task, text }];
      return next.length > MAX_LOG_LINES ? next.slice(-MAX_LOG_LINES) : next;
    });
  }, []);

  const store = useUpdateTask("store", "run_store_update", onLine);
  const winget = useUpdateTask("winget", "run_winget_upgrade", onLine);
  const windowsUpdate = useUpdateTask(
    "windowsUpdate",
    "run_windows_update_scan",
    onLine,
  );

  const tasks = useMemo(
    () => ({ store, winget, windowsUpdate }),
    [store, winget, windowsUpdate],
  );

  const anyRunning =
    runningAll ||
    Object.values(tasks).some((t) => t.state.status === "running");

  const anyError = Object.values(tasks).some((t) => t.state.status === "error");

  const runAll = async () => {
    if (anyRunning) return;
    setRunningAll(true);
    try {
      for (const meta of TASKS) {
        await tasks[meta.id].run();
      }
    } finally {
      setRunningAll(false);
    }
  };

  return (
    <div className="shell">
      <div className="bg-blobs" aria-hidden="true">
        <div className="blob blob-a" />
        <div className="blob blob-b" />
        <div className="blob blob-c" />
      </div>

      <main className="content">
        <header className="topbar">
          <div className="brand">
            <span className="brand-mark" aria-hidden="true">
              ⟳
            </span>
            <div>
              <h1>WinOps Agent</h1>
              <p>One-click updates for Store, Winget &amp; Windows Update</p>
            </div>
          </div>
          <button
            className="btn btn-primary"
            onClick={runAll}
            disabled={anyRunning}
          >
            {anyRunning ? "Updating…" : "Update Everything"}
          </button>
        </header>

        <div className="cards">
          {TASKS.map((meta) => (
            <TaskCard
              key={meta.id}
              meta={meta}
              state={tasks[meta.id].state}
              busy={anyRunning}
              onRun={() => void tasks[meta.id].run()}
            />
          ))}
        </div>

        <LogConsole lines={log} forceOpen={anyError} />
      </main>
    </div>
  );
}
