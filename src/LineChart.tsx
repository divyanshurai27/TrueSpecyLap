// Small live line chart for the load tests: one series over 0–60 s, an optional
// dashed reference line (base speed, hot temperature), no chart library.

const W = 600;
const H = 180;

export function LineChart(props: {
  points: { t: number; v: number }[];
  duration: number;
  /** Top of the y axis; ticks every `step`. */
  yMax: number;
  step: number;
  tick: (v: number) => string;
  reference?: { v: number; label: string };
  label: string;
}) {
  const { points, duration, yMax, step, tick, reference } = props;
  const x = (t: number) => (t / duration) * W;
  const y = (v: number) => H - (Math.min(v, yMax) / yMax) * H;
  const line = points.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)} ${y(p.v).toFixed(1)}`).join(" ");
  const area = points.length
    ? `${line} L${x(points[points.length - 1].t).toFixed(1)} ${H} L${x(points[0].t).toFixed(1)} ${H} Z`
    : "";
  const ticks = Array.from({ length: Math.round(yMax / step) + 1 }, (_, i) => i * step);

  return (
    <div className="chart" role="img" aria-label={props.label}>
      <div className="chart-y">
        {ticks
          .slice()
          .reverse()
          .map((t) => (
            <span key={t}>{tick(t)}</span>
          ))}
      </div>
      <div className="chart-plot">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none">
          {ticks.map((t) => (
            <line key={t} x1={0} x2={W} y1={y(t)} y2={y(t)} className="grid" />
          ))}
          {reference && <line x1={0} x2={W} y1={y(reference.v)} y2={y(reference.v)} className="base" />}
          {area && <path d={area} className="area" />}
          {line && <path d={line} className="line" />}
        </svg>
        {reference && (
          <span className="base-label" style={{ top: `${(y(reference.v) / H) * 100}%` }}>
            {reference.label}
          </span>
        )}
        <div className="chart-x">
          <span>0 s</span>
          <span>{duration / 2} s</span>
          <span>{duration} s</span>
        </div>
      </div>
    </div>
  );
}
