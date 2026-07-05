import { useEffect, useRef, useState } from "react";
import type { LogLine, TaskId } from "../types";

interface Props {
  lines: LogLine[];
  forceOpen: boolean;
}

const TASK_CLASS: Record<TaskId, string> = {
  store: "log-store",
  winget: "log-winget",
  windowsUpdate: "log-wu",
};

const TASK_PREFIX: Record<TaskId, string> = {
  store: "store",
  winget: "winget",
  windowsUpdate: "wu",
};

/** Collapsible raw terminal output, colour-prefixed per task. */
export function LogConsole({ lines, forceOpen }: Props) {
  const [open, setOpen] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (forceOpen) setOpen(true);
  }, [forceOpen]);

  useEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [lines, open]);

  return (
    <section className={`console glass ${open ? "console-open" : ""}`}>
      <button className="console-toggle" onClick={() => setOpen((o) => !o)}>
        <span className={`chevron ${open ? "chevron-up" : ""}`} aria-hidden="true" />
        {open ? "Hide raw output" : "Show raw output"}
        {lines.length > 0 && <span className="console-count">{lines.length}</span>}
      </button>
      {open && (
        <div className="console-body" ref={scroller}>
          {lines.length === 0 ? (
            <p className="console-empty">No output yet — run a task above.</p>
          ) : (
            lines.map((line, i) => (
              <div className="console-line" key={i}>
                <span className={`console-tag ${TASK_CLASS[line.task]}`}>
                  {TASK_PREFIX[line.task]}
                </span>
                <span className="console-text">{line.text}</span>
              </div>
            ))
          )}
        </div>
      )}
    </section>
  );
}
