interface Props {
  /** 0–100, or null for indeterminate spin. */
  percent: number | null;
  size?: number;
  accent?: string;
}

export function ProgressRing({ percent, size = 44, accent }: Props) {
  const stroke = 4;
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const indeterminate = percent == null;
  const dash = indeterminate ? c * 0.28 : (c * Math.min(percent, 100)) / 100;

  return (
    <svg
      className={`ring ${indeterminate ? "ring-spin" : ""}`}
      width={size}
      height={size}
      viewBox={`0 0 ${size} ${size}`}
      role="progressbar"
      aria-valuenow={percent ?? undefined}
    >
      <circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        stroke="rgba(255,255,255,0.12)"
        strokeWidth={stroke}
      />
      <circle
        cx={size / 2}
        cy={size / 2}
        r={r}
        fill="none"
        stroke={accent ?? "var(--accent)"}
        strokeWidth={stroke}
        strokeLinecap="round"
        strokeDasharray={`${dash} ${c - dash}`}
        transform={`rotate(-90 ${size / 2} ${size / 2})`}
        style={{ transition: indeterminate ? undefined : "stroke-dasharray 0.4s ease" }}
      />
      {!indeterminate && (
        <text
          x="50%"
          y="50%"
          dominantBaseline="central"
          textAnchor="middle"
          className="ring-label"
        >
          {Math.round(percent)}%
        </text>
      )}
    </svg>
  );
}
