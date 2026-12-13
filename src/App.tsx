import { useEffect, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Mode, ScanReport, Status } from "./types";
import { CheckRow } from "./CheckRow";
import { CpuTest } from "./CpuTest";
import { GpuTest } from "./GpuTest";
import { SsdTest } from "./SsdTest";
import { ManualTests } from "./ManualTests";
import {
  CATEGORY_ICON,
  IconArrow,
  IconGauge,
  IconGrid,
  IconInfo,
  IconList,
  IconMoon,
  IconNew,
  IconSun,
  IconPrint,
  IconRefresh,
  IconShield,
  IconUsed,
  LogoMark,
  StatusGlyph,
} from "./icons";
import { UpdateBanner, UpdateSettings, useUpdater } from "./updates";

type Screen =
  | { kind: "start" }
  | { kind: "scanning"; mode: Mode; done: string[] }
  | { kind: "report"; report: ScanReport }
  | { kind: "error"; message: string };

type Page = "overview" | "checks" | "tests" | "device";

const PAGES: { id: Page; label: string; icon: () => ReactNode }[] = [
  { id: "overview", label: "Overview", icon: IconGrid },
  { id: "checks", label: "Health checks", icon: IconList },
  { id: "tests", label: "Tests", icon: IconGauge },
  { id: "device", label: "Device details", icon: IconInfo },
];

/** Matches STEPS in src-tauri/src/collect.rs. The steps run side by side. */
const SCAN_STEPS: { id: string; label: string }[] = [
  { id: "system", label: "System and Windows" },
  { id: "cpu", label: "Processor and memory" },
  { id: "graphics", label: "Graphics" },
  { id: "storage", label: "Storage" },
  { id: "battery", label: "Battery" },
];

const inTauri = "__TAURI_INTERNALS__" in window;

type Theme = "light" | "dark";
const THEME_KEY = "truespecylap.theme";

function savedTheme(): Theme {
  return localStorage.getItem(THEME_KEY) === "dark" ? "dark" : "light";
}

/** Reports always print in the light theme; the chosen theme comes back afterwards. */
function printReport(theme: Theme) {
  const root = document.documentElement;
  root.dataset.theme = "light";
  window.addEventListener("afterprint", () => (root.dataset.theme = theme), { once: true });
  window.print();
}

/** Outside Tauri (`npm run dev` in a browser) the UI runs on sample data. */
async function runScan(mode: Mode, onStep: (id: string) => void): Promise<ScanReport> {
  if (inTauri) {
    const { listen } = await import("@tauri-apps/api/event");
    const unlisten = await listen<string>("scan-progress", (e) => onStep(e.payload));
    try {
      return await invoke<ScanReport>("run_scan", { mode });
    } finally {
      unlisten();
    }
  }
  if (import.meta.env.DEV) {
    const { sampleReport } = await import("./dev/sampleReport");
    for (const [i, id] of ["system", "battery", "cpu", "storage", "graphics"].entries())
      setTimeout(() => onStep(id), 500 + i * 450);
    await new Promise((r) => setTimeout(r, 2800));
    return { ...sampleReport, mode };
  }
  throw new Error("TrueSpecyLap must be run as the desktop app.");
}

/** Dev-only deep links (#scanning, #report, #checks, #tests, #tests-run, #device) for designing screens. */
async function initialState(): Promise<{ screen: Screen; page: Page }> {
  const start = { screen: { kind: "start" } as Screen, page: "overview" as Page };
  if (inTauri || !import.meta.env.DEV) return start;
  const hash = location.hash.slice(1);
  if (hash === "scanning") return { ...start, screen: { kind: "scanning", mode: "used", done: ["system", "battery"] } };
  if (["report", "checks", "device"].includes(hash) || hash.startsWith("tests")) {
    const { sampleReport } = await import("./dev/sampleReport");
    return {
      screen: { kind: "report", report: sampleReport },
      page: hash === "report" ? "overview" : hash.startsWith("tests") ? "tests" : (hash as Page),
    };
  }
  return start;
}

export default function App() {
  const [screen, setScreen] = useState<Screen>({ kind: "start" });
  const [page, setPage] = useState<Page>("overview");
  const [theme, setTheme] = useState<Theme>(savedTheme);
  // One test at a time: each card is disabled while another one runs.
  const [runningTest, setRunningTest] = useState<"cpu" | "gpu" | "ssd" | null>(null);
  const testRunning = runningTest !== null;
  const track = (id: "cpu" | "gpu" | "ssd") => (running: boolean) =>
    setRunningTest((cur) => (running ? id : cur === id ? null : cur));
  const [baseMhz, setBaseMhz] = useState<number | null>(null);
  const updater = useUpdater();

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem(THEME_KEY, theme);
  }, [theme]);

  useEffect(() => {
    initialState().then((s) => {
      setScreen(s.screen);
      setPage(s.page);
    });
  }, []);

  async function scan(mode: Mode) {
    setPage("overview");
    setScreen({ kind: "scanning", mode, done: [] });
    try {
      const report = await runScan(mode, (id) =>
        setScreen((s) => (s.kind === "scanning" ? { ...s, done: [...s.done, id] } : s)),
      );
      setScreen({ kind: "report", report });
      if (inTauri) setBaseMhz(await invoke<number | null>("cpu_base_mhz"));
    } catch (e) {
      setScreen({ kind: "error", message: String(e) });
    }
  }

  const hasReport = screen.kind === "report";
  const title =
    screen.kind === "report"
      ? PAGES.find((p) => p.id === page)!.label
      : screen.kind === "scanning"
        ? "Scanning"
        : "Welcome";

  return (
    <div className="shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">
            <LogoMark />
          </span>
          <span className="brand-name">TrueSpecyLap</span>
        </div>
        <nav>
          {PAGES.map((p) => (
            <button
              key={p.id}
              className={`nav-item ${hasReport && page === p.id ? "active" : ""}`}
              disabled={!hasReport}
              onClick={() => setPage(p.id)}
            >
              <p.icon />
              {p.label}
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <div className="theme-toggle" role="radiogroup" aria-label="Theme">
            <button
              role="radio"
              aria-checked={theme === "light"}
              className={theme === "light" ? "on" : ""}
              onClick={() => setTheme("light")}
            >
              <IconSun /> Light
            </button>
            <button
              role="radio"
              aria-checked={theme === "dark"}
              className={theme === "dark" ? "on" : ""}
              onClick={() => setTheme("dark")}
            >
              <IconMoon /> Dark
            </button>
          </div>
          <span className="foot-line">
            <IconShield /> Read-only · Private
          </span>
          <UpdateSettings u={updater} />
        </div>
      </aside>

      <div className="main">
        <header className="header">
          <h1>{title}</h1>
          {hasReport && (
            <div className="header-actions no-print">
              <button className="btn" onClick={() => printReport(theme)}>
                <IconPrint /> Save as PDF
              </button>
              <button
                className="btn"
                disabled={testRunning}
                title={testRunning ? "Wait for the test to finish" : undefined}
                onClick={() => setScreen({ kind: "start" })}
              >
                <IconRefresh /> New scan
              </button>
            </div>
          )}
        </header>

        <div className="no-print">
          <UpdateBanner u={updater} />
        </div>
        <div className="content">
          {screen.kind === "start" && <Welcome onScan={scan} />}
          {screen.kind === "scanning" && <ScanProgress mode={screen.mode} done={screen.done} />}
          {screen.kind === "error" && (
            <div className="card pad">
              <h2 className="card-title">The scan could not finish</h2>
              <p className="error-text">{screen.message}</p>
              <button className="btn" onClick={() => setScreen({ kind: "start" })}>
                Back
              </button>
            </div>
          )}
          {screen.kind === "report" && (
            <>
              <div className={`page ${page === "overview" ? "active" : ""}`}>
                <Overview report={screen.report} onShowChecks={() => setPage("checks")} />
              </div>
              <div className={`page ${page === "checks" ? "active" : ""}`}>
                <Checks report={screen.report} />
              </div>
              <div className={`page no-print ${page === "tests" ? "active" : ""}`}>
                <div className="tests">
                  <CpuTest
                    baseMhz={baseMhz}
                    busy={testRunning && runningTest !== "cpu"}
                    onReport={(report) => setScreen({ kind: "report", report })}
                    onRunningChange={track("cpu")}
                  />
                  <GpuTest
                    theme={theme}
                    busy={testRunning && runningTest !== "gpu"}
                    onReport={(report) => setScreen({ kind: "report", report })}
                    onRunningChange={track("gpu")}
                  />
                  <SsdTest
                    busy={testRunning && runningTest !== "ssd"}
                    onReport={(report) => setScreen({ kind: "report", report })}
                    onRunningChange={track("ssd")}
                  />
                  <ManualTests
                    report={screen.report}
                    busy={testRunning}
                    onReport={(report) => setScreen({ kind: "report", report })}
                  />
                </div>
              </div>
              <div className={`page ${page === "device" ? "active" : ""}`}>
                <Device report={screen.report} />
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

// ------------------------------------------------------------------ welcome

function Welcome({ onScan }: { onScan: (mode: Mode) => void }) {
  const [mode, setMode] = useState<Mode>("used");
  return (
    <div className="welcome">
      <div className="card pad">
        <h2 className="card-title">Check this laptop</h2>
        <p className="muted">
          Choose what you are checking. The scan reads hardware information and changes nothing.
        </p>

        <div className="choice" role="radiogroup" aria-label="Laptop type">
          <ChoiceOption
            selected={mode === "used"}
            onClick={() => setMode("used")}
            icon={<IconUsed />}
            title="Used or refurbished"
            text="Find wear, hidden faults and spec mismatches before you pay."
          />
          <ChoiceOption
            selected={mode === "new"}
            onClick={() => setMode("new")}
            icon={<IconNew />}
            title="New"
            text="Confirm it is really new and working, within the return window."
          />
        </div>

        <div className="welcome-actions">
          <button className="btn primary" onClick={() => onScan(mode)}>
            Start scan
          </button>
          <span className="muted small">Takes a few seconds</span>
        </div>
      </div>

      <div className="card pad">
        <h2 className="card-title">What is checked</h2>
        <ul className="scope">
          {[
            ["System", "Model, serial, Windows"],
            ["CPU", "Processor model and cores"],
            ["GPU", "Graphics chip, memory, power limit"],
            ["Memory", "Size, channels, speed"],
            ["Storage", "Drive health and type"],
            ["Battery", "Health and charge cycles"],
            ["Display", "Resolution and refresh rate"],
          ].map(([cat, text]) => {
            const Icon = CATEGORY_ICON[cat];
            return (
              <li key={cat}>
                <span className="scope-icon">{Icon && <Icon />}</span>
                <span>
                  <strong>{cat}</strong>
                  <span className="muted"> · {text}</span>
                </span>
              </li>
            );
          })}
        </ul>
        <p className="muted small">After the scan, run the CPU, GPU and SSD tests from Tests.</p>
      </div>
    </div>
  );
}

function ChoiceOption(props: {
  selected: boolean;
  onClick: () => void;
  icon: ReactNode;
  title: string;
  text: string;
}) {
  return (
    <button
      role="radio"
      aria-checked={props.selected}
      className={`choice-option ${props.selected ? "selected" : ""}`}
      onClick={props.onClick}
    >
      <span className="choice-icon">{props.icon}</span>
      <span className="choice-text">
        <strong>{props.title}</strong>
        <span>{props.text}</span>
      </span>
      <span className="radio" aria-hidden />
    </button>
  );
}

// ------------------------------------------------------------------ scanning

function ScanProgress({ mode, done }: { mode: Mode; done: string[] }) {
  // Every step runs at once; each ticks off as its result arrives, then the report is built.
  const steps = [...SCAN_STEPS, { id: "report", label: "Building your report" }];
  const finished = (id: string) =>
    id === "report" ? false : done.includes(id);
  const active = (id: string) =>
    id === "report" ? SCAN_STEPS.every((s) => done.includes(s.id)) : !done.includes(id);
  const pct = Math.round(((done.length + 0.5) / steps.length) * 100);

  return (
    <div className="card pad scan-card">
      <h2 className="card-title">
        Scanning this laptop <span className="muted">({mode === "used" ? "used" : "new"} laptop check)</span>
      </h2>
      <div className="progress" aria-hidden>
        <div className="progress-bar" style={{ width: `${pct}%` }} />
      </div>
      <ol className="steps">
        {steps.map((s) => (
          <li key={s.id} className={finished(s.id) ? "done" : active(s.id) ? "active" : ""}>
            <span className="step-mark">{finished(s.id) ? <StatusGlyph status="pass" /> : <span className="ring" />}</span>
            {s.label}
          </li>
        ))}
      </ol>
    </div>
  );
}

// ------------------------------------------------------------------ overview

function Overview({ report, onShowChecks }: { report: ScanReport; onShowChecks: () => void }) {
  const { verdict, summary } = report;
  const count = (s: Status[]) => report.checks.filter((c) => s.includes(c.status)).length;
  const attention = report.checks.filter((c) => c.status === "fail" || c.status === "warning");

  return (
    <div className="overview">
      <div className={`card verdict ${verdict.level}`}>
        <span className="verdict-badge">
          <StatusGlyph status={verdict.level} size={28} />
        </span>
        <div>
          <div className="eyebrow">
            {report.mode === "used" ? "Used laptop check" : "New laptop check"}
          </div>
          <h2 className="verdict-title">{verdict.headline}</h2>
          {verdict.partial && (
            <p className="muted small">
              Provisional result: some tests have not been run yet. Run the load and speed tests from Tests.
            </p>
          )}
        </div>
      </div>

      <div className="stats">
        <Stat n={count(["pass"])} label="Passed" tone="pass" />
        <Stat n={count(["warning"])} label="Warnings" tone="warning" />
        <Stat n={count(["fail"])} label="Failed" tone="fail" />
        <Stat n={count(["notTested", "notSupported"])} label="Not run" tone="neutral" />
      </div>

      <div className="two-col">
        <div className="card">
          <div className="card-head">
            <h2 className="card-title">Needs attention</h2>
            <button className="link" onClick={onShowChecks}>
              All checks <IconArrow />
            </button>
          </div>
          {attention.length === 0 ? (
            <p className="empty">
              <StatusGlyph status="pass" /> Nothing needs attention.
            </p>
          ) : (
            <ul className="attention">
              {attention.map((c) => (
                <li key={c.id} className={c.status}>
                  <StatusGlyph status={c.status} />
                  <div>
                    <div className="row-title">
                      {c.title} <span className="row-value">{c.value}</span>
                    </div>
                    {c.recommendation && <div className="muted small">{c.recommendation}</div>}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="card">
          <div className="card-head">
            <h2 className="card-title">Device</h2>
          </div>
          <dl className="kv">
            <KV k="Laptop" v={summary.laptop} />
            <KV k="Processor" v={summary.cpu} />
            <KV k="Graphics" v={summary.gpu} />
            <KV k="Memory" v={summary.ram} />
            <KV k="Storage" v={summary.storage} />
            <KV k="Windows" v={summary.os} />
          </dl>
        </div>
      </div>
    </div>
  );
}

function Stat({ n, label, tone }: { n: number; label: string; tone: string }) {
  return (
    <div className={`card stat ${tone}`}>
      <span className="stat-n">{n}</span>
      <span className="stat-l">{label}</span>
    </div>
  );
}

function KV({ k, v }: { k: string; v: string }) {
  return (
    <div className="kv-row">
      <dt>{k}</dt>
      <dd>{v || "Unknown"}</dd>
    </div>
  );
}

// ------------------------------------------------------------------ checks

function Checks({ report }: { report: ScanReport }) {
  const categories = [...new Set(report.checks.map((c) => c.category))];
  return (
    <div className="checks">
      {categories.map((cat) => {
        const Icon = CATEGORY_ICON[cat];
        const items = report.checks.filter((c) => c.category === cat);
        return (
          <section key={cat} className="card group">
            <div className="group-head">
              <span className="group-icon">{Icon && <Icon />}</span>
              <h2 className="card-title">{cat}</h2>
              <span className="muted small">
                {items.length} {items.length === 1 ? "check" : "checks"}
              </span>
            </div>
            {items.map((c) => (
              <CheckRow key={c.id} check={c} />
            ))}
          </section>
        );
      })}
    </div>
  );
}

// ------------------------------------------------------------------ device

function Device({ report }: { report: ScanReport }) {
  const { summary } = report;
  const extra = report.checks.filter(
    (c) => c.status === "info" && !["system", "cpu", "ram"].includes(c.id),
  );
  const system = report.checks.find((c) => c.id === "system");
  return (
    <div className="card">
      <dl className="kv wide">
        <KV k="Laptop" v={summary.laptop} />
        <KV k="Processor" v={summary.cpu} />
        <KV k="Graphics" v={summary.gpu} />
        <KV k="Memory" v={summary.ram} />
        <KV k="Storage" v={summary.storage} />
        <KV k="Windows" v={summary.os} />
        {extra.map((c) => (
          <KV key={c.id} k={c.title} v={c.value} />
        ))}
      </dl>
      {system?.detail && <p className="device-note muted small">{system.detail}</p>}
    </div>
  );
}
