import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { IconInfo } from "./icons";

const inTauri = "__TAURI_INTERNALS__" in window;

export type TestKind = "cpu" | "gpu" | "ssd";

type Program = { name: string; cpuPct: number; gpuPct: number; diskMbs: number };
type Activity = { busy: boolean; cpuPct: number; gpuPct: number | null; diskMbs: number; top: Program[] };

type State = { kind: "idle" } | { kind: "checking" } | { kind: "busy"; activity: Activity };

/**
 * Before a load test, checks that no other program is keeping the CPU, GPU or disk busy.
 * `clear()` resolves true when the test can start; otherwise a notice explains what is busy.
 */
export function useBackgroundCheck(kind: TestKind) {
  const [state, setState] = useState<State>({ kind: "idle" });

  async function clear(): Promise<boolean> {
    setState({ kind: "checking" });
    try {
      const activity = inTauri ? await invoke<Activity>("background_activity", { kind }) : await simulate(kind);
      if (activity.busy) {
        setState({ kind: "busy", activity });
        return false;
      }
    } catch {
      // The check is a courtesy: if Windows will not say, run the test anyway.
    }
    setState({ kind: "idle" });
    return true;
  }

  function notice(start: (skipCheck: boolean) => void) {
    if (state.kind !== "busy") return null;
    return (
      <BusyNotice
        kind={kind}
        activity={state.activity}
        onRetry={() => start(false)}
        onStartAnyway={() => {
          setState({ kind: "idle" });
          start(true);
        }}
      />
    );
  }

  return { checking: state.kind === "checking", clear, notice };
}

/** Windows process names people will not recognise. */
const FRIENDLY: Record<string, string> = {
  MsMpEng: "Microsoft Defender antivirus",
  MpDefenderCoreService: "Microsoft Defender antivirus",
  NisSrv: "Microsoft Defender antivirus",
  TiWorker: "Windows Update",
  TrustedInstaller: "Windows Update",
  MoUsoCoreWorker: "Windows Update",
  wuauclt: "Windows Update",
  SearchIndexer: "Windows Search indexing",
  SearchProtocolHost: "Windows Search indexing",
  CompatTelRunner: "Windows compatibility check",
  OneDrive: "OneDrive sync",
  msedge: "Microsoft Edge",
  chrome: "Google Chrome",
  firefox: "Firefox",
  Teams: "Microsoft Teams",
  "ms-teams": "Microsoft Teams",
  System: "Windows (System)",
  svchost: "Windows services",
  dwm: "Windows desktop graphics",
};

const pct = (v: number) => `${Math.round(v)}%`;
const mbs = (v: number) => `${v >= 10 ? Math.round(v) : v.toFixed(1)} MB/s`;

function BusyNotice(props: { kind: TestKind; activity: Activity; onRetry: () => void; onStartAnyway: () => void }) {
  const a = props.activity;
  const what =
    props.kind === "gpu" && (a.gpuPct ?? 0) >= 20
      ? `the graphics card is already ${pct(a.gpuPct ?? 0)} busy`
      : props.kind === "ssd" && a.diskMbs >= 20
        ? `the drive is already moving ${mbs(a.diskMbs)}`
        : `the processor is already ${pct(a.cpuPct)} busy`;
  const top = a.top.map((p) => {
    const parts = [
      p.cpuPct >= 3 && `${pct(p.cpuPct)} CPU`,
      p.gpuPct >= 5 && `${pct(p.gpuPct)} GPU`,
      p.diskMbs >= 5 && `${mbs(p.diskMbs)} disk`,
    ].filter(Boolean);
    return { name: FRIENDLY[p.name] ?? p.name, use: parts.join(", ") };
  });

  return (
    <div className="notice warning background-notice">
      <IconInfo />
      <div>
        <strong>Something else is running: {what}.</strong> That takes from the test and can make a
        healthy laptop look slower. Close other programs, or wait for Windows Update or an antivirus
        scan to finish, then check again.
        {top.length > 0 ? (
          <ul className="busy-list">
            {top.map((p) => (
              <li key={p.name + p.use}>
                <strong>{p.name}</strong> <span className="muted">· {p.use}</span>
              </li>
            ))}
          </ul>
        ) : (
          <p className="muted small">No single program stands out: many small ones add up.</p>
        )}
        <div className="notice-actions">
          <button className="btn" onClick={props.onStartAnyway}>
            Start anyway
          </button>
          <button className="btn primary" onClick={props.onRetry}>
            Check again
          </button>
        </div>
      </div>
    </div>
  );
}

/** Browser preview only: a link ending in -busy shows the warning, otherwise the system looks idle. */
async function simulate(kind: TestKind): Promise<Activity> {
  await new Promise((r) => setTimeout(r, 800));
  const busy = location.hash.endsWith("-busy");
  return {
    busy,
    cpuPct: busy ? 48 : 4,
    gpuPct: busy && kind === "gpu" ? 35 : 2,
    diskMbs: busy && kind === "ssd" ? 60 : 1,
    top: busy
      ? [
          { name: "MsMpEng", cpuPct: 21, gpuPct: 0, diskMbs: kind === "ssd" ? 48 : 0 },
          { name: "chrome", cpuPct: 14, gpuPct: kind === "gpu" ? 30 : 0, diskMbs: 0 },
          { name: "OneDrive", cpuPct: 6, gpuPct: 0, diskMbs: 9 },
        ]
      : [],
  };
}
