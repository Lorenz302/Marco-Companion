import { useId } from "react";

interface SparklineChartProps {
  values: number[];
  secondaryValues?: number[];
  max?: number;
  height?: number;
  primaryColor?: string;
  secondaryColor?: string;
  unit?: string;
}

export function SparklineChart({
  values,
  secondaryValues,
  max = 100,
  height = 84,
  primaryColor = "var(--color-sky-500)",
  secondaryColor = "#34d399",
}: SparklineChartProps) {
  const gradId = useId().replace(/:/g, "");
  const gradId2 = `${gradId}_2`;
  const w = 320;
  const h = height;
  const padY = 6;
  const plotH = h - padY * 2;

  const series = values.length >= 2 ? values : [0, ...values, 0];
  const sec = secondaryValues && secondaryValues.length >= 2 ? secondaryValues : null;

  const dynamicMax =
    max > 0
      ? max
      : Math.max(
          1,
          ...series,
          ...(sec ?? []),
        ) * 1.15;

  const toPoints = (arr: number[]) =>
    arr.map((v, idx) => {
      const x = (idx / Math.max(1, arr.length - 1)) * w;
      const clamped = Math.max(0, Math.min(dynamicMax, v));
      const y = padY + plotH - (clamped / dynamicMax) * plotH;
      return { x, y };
    });

  const pts = toPoints(series);
  const lineD = pts.map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ");
  const areaD = `${lineD} L${w},${h} L0,${h} Z`;
  const last = pts[pts.length - 1];

  const secPts = sec ? toPoints(sec) : null;
  const secLineD = secPts
    ? secPts.map((p, i) => `${i === 0 ? "M" : "L"}${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(" ")
    : "";
  const secAreaD = secLineD ? `${secLineD} L${w},${h} L0,${h} Z` : "";

  return (
    <svg
      viewBox={`0 0 ${w} ${h}`}
      preserveAspectRatio="none"
      className="w-full rounded-lg bg-zinc-950/80 border border-zinc-800/70 overflow-hidden"
      style={{ height: `${height}px` }}
    >
      <defs>
        <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={primaryColor} stopOpacity="0.38" />
          <stop offset="100%" stopColor={primaryColor} stopOpacity="0.02" />
        </linearGradient>
        {sec && (
          <linearGradient id={gradId2} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={secondaryColor} stopOpacity="0.28" />
            <stop offset="100%" stopColor={secondaryColor} stopOpacity="0.02" />
          </linearGradient>
        )}
      </defs>

      {/* Subtle horizontal gridlines */}
      <line x1="0" y1={h * 0.25} x2={w} y2={h * 0.25} stroke="rgba(255,255,255,0.05)" strokeWidth="1" />
      <line x1="0" y1={h * 0.5}  x2={w} y2={h * 0.5}  stroke="rgba(255,255,255,0.06)" strokeWidth="1" />
      <line x1="0" y1={h * 0.75} x2={w} y2={h * 0.75} stroke="rgba(255,255,255,0.05)" strokeWidth="1" />

      {sec && secAreaD && (
        <>
          <path d={secAreaD} fill={`url(#${gradId2})`} />
          <path d={secLineD} fill="none" stroke={secondaryColor} strokeWidth="2" strokeLinejoin="round" />
        </>
      )}

      <path d={areaD} fill={`url(#${gradId})`} />
      <path d={lineD} fill="none" stroke={primaryColor} strokeWidth="2.2" strokeLinejoin="round" />

      {last && (
        <circle cx={last.x} cy={last.y} r="3.2" fill={primaryColor} stroke="#09090b" strokeWidth="1.2" />
      )}
    </svg>
  );
}
