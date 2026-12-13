import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CheckResult, CpuSample, CpuTestOutcome, PowerStatus, ScanReport } from "./types";
import { CheckRow } from "./CheckRow";
import { IconCpu, IconPlay, IconPlug, IconStop } from "./icons";

const DURATION = 60;
const inTauri = "__TAURI_INTERNALS__" in window;

type Run =
  | { kind: "idle" }
  | { kind: "running" }
  | { kind: "done"; check: CheckResult }
  | { kind: "error"; message: string };

const ghz = (mhz: number | null | undefined) => (mhz ? `${(mhz / 1000).toFixed(2)} GHz` : "–");

/** The CPU load test card: start/stop, live clock chart, result. */
export function CpuTest(props: {
  baseMhz: number | null;
  onReport: (r: ScanReport) => void;
  onRunningChange: (running: boolean) => void;
}) {
  const [run, setRun] = useState<Run>({ kind: "idle" });
  const [samples, setSamples] = useState<CpuSample[]>([]);
  const [baseMhz, setBaseMhz] = useState<number | null>(props.baseMhz);
  const power = usePowerStatus(run.kind !== "running");
  const running = run.kind === "running";
  const last = samples[samples.length - 1];

  useEffect(() => setBaseMhz(props.baseMhz), [props.baseMhz]);
  useEffect(() => props.onRunningChange(running), [running]); // eslint-disable-line react-hooks/exhaustive-deps

  // Dev-only: #tests-run starts a simulated run for designing the screen.
  const autoStarted = useRef(false);
  useEffect(() => {
    if (!inTauri && import.meta.env.DEV && location.hash === "#tests-run" && !autoStarted.current) {
      autoStarted.current = true;
      start();
    }
  }); // eslint-disable-line react-hooks/exhaustive-deps

  async function start() {
    setSamples([]);
    setRun({ kind: "running" });
    if (!inTauri) setBaseMhz((b) => b ?? 2000);
    try {
      const outcome = inTauri
        ? await runInTauri((s) => setSamples((prev) => [...prev, s]))
        : await simulate(props.baseMhz ?? 2000, (s) => setSamples((prev) => [...prev, s]));
      if (outcome.baseMhz) setBaseMhz(outcome.baseMhz);
      if (outcome.report) props.onReport(outcome.report);
      setRun({ kind: "done", check: outcome.check });
    } catch (e) {
      setRun({ kind: "error", message: String(e) });
    }
  }

  function stop() {
    if (inTauri) invoke("stop_cpu_test");
    else simStop = true;
  }

  const needsCharger = !running && power !== null && !power.onAc;

  return (
    <section className="card test-card">
      <div className="test-head">
        <span className="group-icon">
          <IconCpu />
        </span>
        <div className="test-title">
          <h2 className="card-title">CPU load and throttling test</h2>
          <p className="muted small">
            Loads every core for one minute and checks that the processor keeps its speed as it heats up.
          </p>
        </div>
        {running ? (
          <button className="btn" onClick={stop}>
            <IconStop /> Stop
          </button>
        ) : (
          <button className="btn primary" onClick={start} disabled={needsCharger}>
            <IconPlay /> {run.kind === "idle" ? "Start test" : "Run again"}
          </button>
        )}
      </div>

      {needsCharger && (
        <div className="notice warning">
          <IconPlug />
          <span>
            <strong>Plug in the charger to run this test.</strong> On battery, Windows slows the
            processor on purpose, so the result would not mean anything.
          </span>
        </div>
      )}
      {run.kind === "error" && <div className="notice fail">{run.message}</div>}

      {run.kind === "idle" && samples.length === 0 ? (
        <ul className="test-facts">
          <li>
            <strong>1 minute</strong>
            <span>Every processor core works at full speed.</span>
          </li>
          <li>
            <strong>Watches the clock</strong>
            <span>Healthy cooling keeps the CPU at or above its base speed.</span>
          </li>
          <li>
            <strong>Stops by itself</strong>
            <span>If the charger is removed, the battery runs low, or you press Stop.</span>
          </li>
          <li>
            <strong>Safe</strong>
            <span>Like a game or video export. Nothing is overclocked or changed.</span>
          </li>
        </ul>
      ) : (
        <div className="test-live">
          <div className="metrics">
            <Metric label={running ? "CPU speed now" : "Last reading"} value={ghz(last?.mhz)} strong />
            <Metric label="Base speed" value={ghz(baseMhz)} />
            <Metric label="Load" value={last?.load != null ? `${Math.round(last.load)}%` : "–"} />
            <Metric label="Time" value={`${last?.t ?? 0} / ${DURATION} s`} />
          </div>
          {running && (
            <div className="progress" aria-hidden>
              <div className="progress-bar" style={{ width: `${((last?.t ?? 0) / DURATION) * 100}%` }} />
            </div>
          )}
          <ClockChart samples={samples} baseMhz={baseMhz} />
        </div>
      )}

      {run.kind === "done" && (
        <div className="test-result">
          <CheckRow check={run.check} />
        </div>
      )}
    </section>
  );
}

function Metric({ label, value, strong }: { label: string; value: string; strong?: boolean }) {
  return (
    <div className={`metric ${strong ? "strong" : ""}`}>
      <span className="metric-l">{label}</span>
      <span className="metric-v">{value}</span>
    </div>
  );
}

// ------------------------------------------------------------------ chart

const W = 600;
const H = 180;

function ClockChart({ samples, baseMhz }: { samples: CpuSample[]; baseMhz: number | null }) {
  const points = samples.filter((s) => s.mhz != null) as (CpuSample & { mhz: number })[];
  const top = Math.max(...points.map((p) => p.mhz), (baseMhz ?? 2000) * 1.5);
  const yMax = Math.ceil((top * 1.1) / 1000) * 1000;
  const x = (t: number) => (t / DURATION) * W;
  const y = (mhz: number) => H - (mhz / yMax) * H;
  const line = points.map((p, i) => `${i ? "L" : "M"}${x(p.t).toFixed(1)} ${y(p.mhz).toFixed(1)}`).join(" ");
  const area = points.length
    ? `${line} L${x(points[points.length - 1].t).toFixed(1)} ${H} L${x(points[0].t).toFixed(1)} ${H} Z`
    : "";
  const ticks = Array.from({ length: yMax / 1000 + 1 }, (_, i) => i * 1000);

  return (
    <div className="chart" role="img" aria-label="CPU speed over the test">
      <div className="chart-y">
        {ticks
          .slice()
          .reverse()
          .map((t) => (
            <span key={t}>{t / 1000} GHz</span>
          ))}
      </div>
      <div className="chart-plot">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none">
          {ticks.map((t) => (
            <line key={t} x1={0} x2={W} y1={y(t)} y2={y(t)} className="grid" />
          ))}
          {baseMhz && <line x1={0} x2={W} y1={y(baseMhz)} y2={y(baseMhz)} className="base" />}
          {area && <path d={area} className="area" />}
          {line && <path d={line} className="line" />}
        </svg>
        {baseMhz && (
          <span className="base-label" style={{ top: `${(y(baseMhz) / H) * 100}%` }}>
            Base speed
          </span>
        )}
        <div className="chart-x">
          <span>0 s</span>
          <span>30 s</span>
          <span>60 s</span>
        </div>
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ data

function usePowerStatus(poll: boolean): PowerStatus | null {
  const [p, setP] = useState<PowerStatus | null>(null);
  useEffect(() => {
    if (!poll) return;
    const read = () =>
      inTauri
        ? invoke<PowerStatus>("power_status").then(setP, () => {})
        : setP({ onAc: true, battery: 80, hasBattery: true });
    read();
    const t = setInterval(read, 3000);
    return () => clearInterval(t);
  }, [poll]);
  return p;
}

async function runInTauri(onSample: (s: CpuSample) => void): Promise<CpuTestOutcome> {
  const unlisten = await listen<CpuSample>("cpu-test-sample", (e) => onSample(e.payload));
  try {
    return await invoke<CpuTestOutcome>("run_cpu_test");
  } finally {
    unlisten();
  }
}

let simStop = false;

/** Browser preview only: a fake run (boost, then settle above base) at 20x speed. */
async function simulate(base: number, onSample: (s: CpuSample) => void): Promise<CpuTestOutcome> {
  simStop = false;
  const all: number[] = [];
  for (let t = 1; t <= DURATION; t++) {
    await new Promise((r) => setTimeout(r, 50));
    if (simStop) break;
    const mhz = (t < 8 ? 3900 : 2950 + 350 * Math.exp(-(t - 8) / 6)) + Math.sin(t * 1.7) * 25;
    all.push(mhz);
    onSample({ t, mhz, load: 100, onAc: true, battery: 80 });
  }
  const sustained = all.slice(-20).reduce((a, b) => a + b, 0) / Math.max(1, all.slice(-20).length);
  const done = all.length === DURATION;
  return {
    stopReason: done ? "completed" : "userStopped",
    baseMhz: base,
    report: null,
    check: {
      id: "test-cpu",
      category: "CPU",
      title: "CPU load and throttling test",
      status: done ? "pass" : "notTested",
      value: done ? `${(sustained / 1000).toFixed(2)} GHz sustained` : "Stopped early",
      detail: done
        ? `Under full load for 60 seconds the CPU held ${(sustained / 1000).toFixed(2)} GHz (base clock ${(base / 1000).toFixed(2)} GHz, peak 3.90 GHz, 24% below peak). Staying at or above base clock means the cooling keeps up. Dropping from the short boost peak is normal.`
        : "The test was stopped before it finished, so there is no result.",
      recommendation: null,
      source: "TrueSpecyLap load test, Windows performance counters",
    },
  };
}
