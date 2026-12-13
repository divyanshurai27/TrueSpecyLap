import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CheckResult, GpuSample, GpuTestOutcome, ScanReport } from "./types";
import { CheckRow } from "./CheckRow";
import { LineChart } from "./LineChart";
import { usePowerStatus } from "./CpuTest";
import { IconGpu, IconPlay, IconPlug, IconStop } from "./icons";
import { useBackgroundCheck } from "./BackgroundCheck";

const DURATION = 60;
/** Matches HOT_C in src-tauri/src/gputest.rs. */
const HOT_C = 87;
const inTauri = "__TAURI_INTERNALS__" in window;

type Run =
  | { kind: "idle" }
  | { kind: "running" }
  | { kind: "done"; check: CheckResult }
  | { kind: "error"; message: string };

/** The GPU load test card: start/stop, live temperature (or load) chart, result. */
export function GpuTest(props: {
  theme: "light" | "dark";
  busy: boolean;
  onReport: (r: ScanReport) => void;
  onRunningChange: (running: boolean) => void;
}) {
  const [run, setRun] = useState<Run>({ kind: "idle" });
  const [samples, setSamples] = useState<GpuSample[]>([]);
  const power = usePowerStatus(run.kind !== "running");
  const running = run.kind === "running";
  const last = samples[samples.length - 1];
  const hasTemp = samples.some((s) => s.tempC != null);

  useEffect(() => props.onRunningChange(running), [running]); // eslint-disable-line react-hooks/exhaustive-deps

  // Dev-only: #tests-gpu-run starts a simulated run for designing the screen.
  const autoStarted = useRef(false);
  useEffect(() => {
    if (!inTauri && import.meta.env.DEV && (location.hash === "#tests-gpu-run" || location.hash === "#tests-all") && !autoStarted.current) {
      autoStarted.current = true;
      start();
    }
  }); // eslint-disable-line react-hooks/exhaustive-deps

  const bg = useBackgroundCheck("gpu");

  async function start(skipCheck = false) {
    if (!skipCheck && !(await bg.clear())) return;
    setSamples([]);
    setRun({ kind: "running" });
    const add = (s: GpuSample) => setSamples((prev) => [...prev, s]);
    try {
      const outcome = inTauri ? await runInTauri(props.theme, add) : await simulate(add);
      if (outcome.report) props.onReport(outcome.report);
      setRun({ kind: "done", check: outcome.check });
    } catch (e) {
      setRun({ kind: "error", message: String(e) });
    }
  }

  function stop() {
    if (inTauri) invoke("stop_gpu_test");
    else simStop = true;
  }

  const needsCharger = !running && power !== null && !power.onAc;

  return (
    <section className="card test-card">
      <div className="test-head">
        <span className="group-icon">
          <IconGpu />
        </span>
        <div className="test-title">
          <h2 className="card-title">GPU load test</h2>
          <p className="muted small">
            Runs the graphics card at full load for one minute and watches how hot it gets.
          </p>
        </div>
        {running ? (
          <button className="btn" onClick={stop}>
            <IconStop /> Stop
          </button>
        ) : (
          <button
            className="btn primary"
            onClick={() => start()}
            disabled={needsCharger || props.busy || bg.checking}
            title={props.busy ? "Wait for the other test to finish" : undefined}
          >
            <IconPlay /> {bg.checking ? "Checking…" : run.kind === "idle" ? "Start test" : "Run again"}
          </button>
        )}
      </div>

      {needsCharger && (
        <div className="notice warning">
          <IconPlug />
          <span>
            <strong>Plug in the charger to run this test.</strong> On battery, Windows limits the
            graphics card on purpose, so the result would not mean anything.
          </span>
        </div>
      )}
      {bg.notice(start)}
      {run.kind === "error" && <div className="notice fail">{run.message}</div>}

      {run.kind === "idle" && samples.length === 0 ? (
        <ul className="test-facts">
          <li>
            <strong>1 minute</strong>
            <span>A small window opens and keeps the graphics card fully busy.</span>
          </li>
          <li>
            <strong>Watches the heat</strong>
            <span>Temperature and clock speed, where the driver reports them.</span>
          </li>
          <li>
            <strong>Stops by itself</strong>
            <span>At {93}°C, if the charger is removed, or when you close the window.</span>
          </li>
          <li>
            <strong>Safe</strong>
            <span>Like a short gaming session. Nothing is overclocked or changed.</span>
          </li>
        </ul>
      ) : (
        <div className="test-live">
          <div className="metrics">
            <Metric
              label={running ? "Temperature now" : "Last temperature"}
              value={last?.tempC != null ? `${Math.round(last.tempC)}°C` : hasTemp ? "–" : "Not reported"}
              strong
            />
            <Metric label="Load" value={last?.load != null ? `${Math.round(last.load)}%` : "–"} />
            <Metric label="Clock" value={last?.clockMhz != null ? `${Math.round(last.clockMhz)} MHz` : "–"} />
            <Metric label="Time" value={`${last?.t ?? 0} / ${DURATION} s`} />
          </div>
          {last?.gpu && <p className="muted small test-gpu">Testing: {last.gpu}</p>}
          {running && (
            <div className="progress" aria-hidden>
              <div className="progress-bar" style={{ width: `${((last?.t ?? 0) / DURATION) * 100}%` }} />
            </div>
          )}
          {hasTemp || samples.length === 0 ? (
            <LineChart
              label="GPU temperature over the test"
              points={samples.filter((s) => s.tempC != null).map((s) => ({ t: s.t, v: s.tempC! }))}
              duration={DURATION}
              yMax={100}
              step={20}
              tick={(v) => `${v}°C`}
              reference={{ v: HOT_C, label: "Hot" }}
            />
          ) : (
            <LineChart
              label="GPU load over the test"
              points={samples.filter((s) => s.load != null).map((s) => ({ t: s.t, v: s.load! }))}
              duration={DURATION}
              yMax={100}
              step={25}
              tick={(v) => `${v}%`}
            />
          )}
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

async function runInTauri(theme: string, onSample: (s: GpuSample) => void): Promise<GpuTestOutcome> {
  const unlisten = await listen<GpuSample>("gpu-test-sample", (e) => onSample(e.payload));
  try {
    return await invoke<GpuTestOutcome>("run_gpu_test", { theme });
  } finally {
    unlisten();
  }
}

let simStop = false;

/** Browser preview only: a fake run (warms up, levels off below "hot") at 20x speed. */
async function simulate(onSample: (s: GpuSample) => void): Promise<GpuTestOutcome> {
  simStop = false;
  let peak = 0;
  let n = 0;
  for (let t = 1; t <= DURATION; t++) {
    await new Promise((r) => setTimeout(r, 50));
    if (simStop) break;
    const tempC = 45 + 30 * (1 - Math.exp(-t / 14)) + Math.sin(t) * 0.4;
    peak = Math.max(peak, tempC);
    n = t;
    onSample({ t, gpu: "NVIDIA GeForce RTX 3050 6GB Laptop GPU", load: 99, tempC, clockMhz: t < 10 ? 1980 : 1890, onAc: true, battery: 80 });
  }
  const done = n === DURATION;
  return {
    stopReason: done ? "completed" : "userStopped",
    report: null,
    check: {
      id: "test-gpu",
      category: "GPU",
      title: "GPU load test",
      status: done ? "pass" : "notTested",
      value: done ? `${Math.round(peak)}°C max` : "Stopped early",
      detail: done
        ? `At full load for 60 seconds the NVIDIA GeForce RTX 3050 6GB Laptop GPU reached ${Math.round(peak)}°C. Clock: 1980 MHz at the start, 1890 MHz at the end. The cooling keeps the graphics card at a safe temperature under load.`
        : "The test was stopped before it finished, so there is no result.",
      recommendation: null,
      source: "TrueSpecyLap load test (WebGPU), Windows graphics driver readings",
    },
  };
}
