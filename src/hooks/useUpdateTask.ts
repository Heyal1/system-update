import { useCallback, useRef, useState } from "react";
import { Channel, invoke } from "@tauri-apps/api/core";
import type { TaskEvent, TaskId, TaskState } from "../types";
import { runMockTask } from "../lib/mock";

const IS_TAURI =
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const INITIAL: TaskState = {
  status: "idle",
  phase: null,
  items: [],
  overallPercent: null,
  overallDetail: null,
  summary: null,
};

export interface UpdateTask {
  state: TaskState;
  run: () => Promise<boolean>;
}

export function useUpdateTask(
  id: TaskId,
  command: string,
  onLine: (task: TaskId, text: string) => void,
): UpdateTask {
  const [state, setState] = useState<TaskState>(INITIAL);
  const running = useRef(false);

  const applyEvent = useCallback(
    (event: TaskEvent) => {
      switch (event.type) {
        case "line":
          onLine(id, event.text);
          break;
        case "phase":
          setState((s) => ({ ...s, phase: event.name }));
          onLine(id, `— ${event.name} —`);
          break;
        case "itemFound":
          setState((s) => {
            if (s.items.some((i) => i.name === event.name)) return s;
            return {
              ...s,
              items: [
                ...s.items,
                {
                  name: event.name,
                  id: event.id,
                  currentVersion: event.currentVersion,
                  newVersion: event.newVersion,
                  percent: null,
                },
              ],
            };
          });
          break;
        case "progress":
          setState((s) => {
            if (event.item) {
              const items = s.items.map((i) =>
                i.name === event.item ? { ...i, percent: event.percent ?? i.percent } : i,
              );
              return { ...s, items };
            }
            return {
              ...s,
              overallPercent: event.percent ?? s.overallPercent,
              overallDetail: event.detail ?? s.overallDetail,
            };
          });
          break;
        case "done":
          setState((s) => ({
            ...s,
            status: event.exitCode === 0 ? "success" : "error",
            phase: null,
            summary: event.summary,
          }));
          onLine(id, `✓ ${event.summary} (exit ${event.exitCode})`);
          break;
      }
    },
    [id, onLine],
  );

  const run = useCallback(async (): Promise<boolean> => {
    if (running.current) return false;
    running.current = true;
    setState({ ...INITIAL, status: "running" });

    let ok = false;
    try {
      if (IS_TAURI) {
        let exitCode = 1;
        const channel = new Channel<TaskEvent>();
        channel.onmessage = (event) => {
          if (event.type === "done") exitCode = event.exitCode;
          applyEvent(event);
        };
        await invoke(command, { onEvent: channel });
        ok = exitCode === 0;
      } else {
        let exitCode = 1;
        await runMockTask(id, (event) => {
          if (event.type === "done") exitCode = event.exitCode;
          applyEvent(event);
        });
        ok = exitCode === 0;
      }
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setState((s) => ({
        ...s,
        status: "error",
        phase: null,
        summary: message,
      }));
      onLine(id, `✗ ${message}`);
    } finally {
      running.current = false;
    }
    return ok;
  }, [applyEvent, command, id, onLine]);

  return { state, run };
}
