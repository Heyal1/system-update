import type { TaskStatus } from "../types";

const LABELS: Record<TaskStatus, string> = {
  idle: "Idle",
  running: "Running",
  success: "Done",
  error: "Failed",
};

export function StatusBadge({ status }: { status: TaskStatus }) {
  return (
    <span className={`badge badge-${status}`}>
      <span className="badge-dot" />
      {LABELS[status]}
    </span>
  );
}
