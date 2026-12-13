import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CheckResult, ScanReport, SsdProgress, SsdTestOutcome } from "./types";
import { CheckRow } from "./CheckRow";
import { IconDisk, IconPlay, IconStop } from "./icons";
import { useBackgroundCheck } from "./BackgroundCheck";

const inTauri = "__TAURI_INTERNALS__" in window;

type Phase = SsdProgress["phase"];
const PHASES: { id: Phase; label: string; hint: string }[] = [
  { id: "write", label: "Write", hint: "Large files" },
  { id: "read", label: "Read", hint: "Large files" },
  { id: "random", label: "Random read", hint: "Small 4 KB blocks" },
];

type Run =
  | { kind: "idle" }
  | { kind: "running" }
  | { kind: "done"; check: CheckResult }
  | { kind: "error"; message: string };

/** The SSD speed test card: three live numbers, then the result. */
export function SsdTest(props: {
  busy: boolean;
  onReport: (r: ScanReport) => void;
  onRunningChange: (running: boolean) => void;
}) {
  const [run, setRun] = useState<Run>({ kind: "idle" });
  const [speeds, setSpeeds] = useState<Partial<Record<Phase, number>>>({});
  const [current, setCurrent] = useState<SsdProgress | null>(null);
  const running = run.kind === "running";

  useEffect(() => props.onRunningChange(running), [running]); // eslint-disable-line react-hooks/exhaustive-deps

  // Dev-only: #tests-ssd-run starts a simulated run for designing the screen.
  const autoStarted = useRef(false);
  useEffect(() => {
    if (!inTauri && import.meta.env.DEV && (location.hash.startsWith("#tests-ssd-run") || location.hash === "#tests-all") && !autoStarted.current) {
      autoStarted.current = true;
      start();
    }
  }); // eslint-disable-line react-hooks/exhaustive-deps

  const bg = useBackgroundCheck("ssd");

  async function start(skipCheck = false) {
    if (!skipCheck && !(await bg.clear())) return;
    setSpeeds({});
    setCurrent(null);
    setRun({ kind: "running" });
    const onProgress = (p: SsdProgress) => {
      setCurrent(p);
      setSpeeds((s) => ({ ...s, [p.phase]: p.mbps }));
    };
    try {
      const outcome = inTauri ? await runInTauri(onProgress) : await simulate(onProgress);
      if (outcome.speeds) {
        const s = outcome.speeds;
        setSpeeds({ write: s.seqWrite, read: s.seqRead, random: s.randomRead });
      }
      if (outcome.report) props.onReport(outcome.report);
      setCurrent(null);
      setRun({ kind: "done", check: outcome.check });
    } catch (e) {
      setCurrent(null);
      setRun({ kind: "error", message: String(e) });
    }
  }

  function stop() {
    if (inTauri) invoke("stop_ssd_test");
    else simStop = true;
  }

  const phaseIndex = current ? PHASES.findIndex((p) => p.id === current.phase) : -1;
  const overall = current ? (phaseIndex + current.done) / PHASES.length : 0;

  return (
    <section className="card test-card">
      <div className="test-head">
        <span className="group-icon">
          <IconDisk />
        </span>
        <div className="test-title">
          <h2 className="card-title">SSD speed test</h2>
          <p className="muted small">
            Measures how fast the Windows drive reads and writes, using a temporary file that is
            deleted afterwards.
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
            disabled={props.busy || bg.checking}
            title={props.busy ? "Wait for the other test to finish" : undefined}
          >
            <IconPlay /> {bg.checking ? "Checking…" : run.kind === "idle" ? "Start test" : "Run again"}
          </button>
        )}
      </div>

      {bg.notice(start)}
      {run.kind === "error" && <div className="notice fail">{run.message}</div>}

      {run.kind === "idle" ? (
        <ul className="test-facts">
          <li>
            <strong>About 15 seconds</strong>
            <span>Writes and reads one 1 GB test file, then small random blocks.</span>
          </li>
          <li>
            <strong>Your files are safe</strong>
            <span>Only the new test file is used. No other file is read or changed.</span>
          </li>
          <li>
            <strong>Cleans up</strong>
            <span>Windows deletes the test file when the test ends, even if the app closes.</span>
          </li>
          <li>
            <strong>Needs 5 GB free</strong>
            <span>Writing 1 GB once is a tiny part of an SSD's lifetime writes.</span>
          </li>
        </ul>
      ) : (
        <div className="test-live">
          <div className="metrics speeds">
            {PHASES.map((p, i) => {
              const v = speeds[p.id];
              const active = running && current?.phase === p.id;
              const waiting = running && (phaseIndex < i || phaseIndex === -1);
              return (
                <div key={p.id} className={`metric speed ${active ? "active" : ""}`}>
                  <span className="metric-l">
                    {p.label} <span className="faint">· {p.hint}</span>
                  </span>
                  <span className="metric-v">
                    {waiting || v == null ? "–" : `${Math.round(v).toLocaleString()} MB/s`}
                  </span>
                </div>
              );
            })}
          </div>
          {running && (
            <>
              <div className="progress" aria-hidden>
                <div className="progress-bar" style={{ width: `${overall * 100}%` }} />
              </div>
              <p className="muted small test-gpu">
                {current ? `${PHASES[phaseIndex]?.label ?? ""}: ${Math.round(current.done * 100)}%` : "Creating the test file…"}
              </p>
            </>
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

async function runInTauri(onProgress: (p: SsdProgress) => void): Promise<SsdTestOutcome> {
  const unlisten = await listen<SsdProgress>("ssd-test-progress", (e) => onProgress(e.payload));
  try {
    return await invoke<SsdTestOutcome>("run_ssd_test");
  } finally {
    unlisten();
  }
}

let simStop = false;

/** Browser preview only. */
async function simulate(onProgress: (p: SsdProgress) => void): Promise<SsdTestOutcome> {
  simStop = false;
  const target: Record<Phase, number> = { write: 1650, read: 2380, random: 290 };
  for (const phase of ["write", "read", "random"] as Phase[]) {
    for (let i = 1; i <= 10; i++) {
      await new Promise((r) => setTimeout(r, 80));
      if (simStop) {
        return { speeds: null, report: null, check: { id: "test-ssd", category: "Storage", title: "SSD speed test", status: "notTested", value: "Stopped early", detail: "The test was stopped before it finished, so there is no result.", recommendation: null, source: "" } };
      }
      onProgress({ phase, done: i / 10, mbps: target[phase] * (0.85 + i * 0.015) });
    }
  }
  return {
    speeds: { seqWrite: 1650, seqRead: 2380, randomRead: 290, randomIops: 71000, freeBytes: 2e11, totalBytes: 5.1e11 },
    report: null,
    check: {
      id: "test-ssd",
      category: "Storage",
      title: "SSD speed test",
      status: "pass",
      value: "2380 MB/s read",
      detail: "The Windows drive (SAMSUNG MZAL4512HBLU-00BL2) read 2380 MB/s and wrote 1650 MB/s in large files, and read small random blocks at 290 MB/s (71000 operations per second). That is normal for a NVMe SSD.",
      recommendation: null,
      source: "TrueSpecyLap speed test on a temporary file in %TEMP% (deleted afterwards)",
    },
  };
}
