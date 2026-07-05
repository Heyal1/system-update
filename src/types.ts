export type TaskId = "store" | "winget" | "windowsUpdate";

/** Structured events streamed from the Rust backend (serde tagged enum). */
export type TaskEvent =
  | { type: "line"; text: string }
  | {
      type: "itemFound";
      name: string;
      id?: string | null;
      currentVersion?: string | null;
      newVersion?: string | null;
    }
  | {
      type: "progress";
      item?: string | null;
      percent?: number | null;
      detail?: string | null;
    }
  | { type: "phase"; name: string }
  | { type: "done"; exitCode: number; summary: string };

export type TaskStatus = "idle" | "running" | "success" | "error";

export interface FoundItem {
  name: string;
  id?: string | null;
  currentVersion?: string | null;
  newVersion?: string | null;
  percent?: number | null;
}

export interface TaskState {
  status: TaskStatus;
  phase: string | null;
  items: FoundItem[];
  overallPercent: number | null;
  overallDetail: string | null;
  summary: string | null;
}

export interface LogLine {
  task: TaskId;
  text: string;
}

export interface TaskMeta {
  id: TaskId;
  command: string;
  title: string;
  description: string;
  accent: string;
}

export const TASKS: TaskMeta[] = [
  {
    id: "store",
    command: "run_store_update",
    title: "Microsoft Store",
    description: "Force an update scan for all installed Store apps via WMI.",
    accent: "var(--accent-store)",
  },
  {
    id: "winget",
    command: "run_winget_upgrade",
    title: "Winget Packages",
    description: "Upgrade every outdated package known to the Windows Package Manager.",
    accent: "var(--accent-winget)",
  },
  {
    id: "windowsUpdate",
    command: "run_windows_update_scan",
    title: "Windows Update",
    description: "List recommended updates and kick off a Windows Update scan.",
    accent: "var(--accent-wu)",
  },
];
