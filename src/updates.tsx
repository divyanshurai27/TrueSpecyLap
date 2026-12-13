// Auto-update, the OwlBreak way: check GitHub Releases, verify the signature, install, restart.
// The Tauri updater verifies every download against the public key in tauri.conf.json,
// so a tampered or unsigned file is rejected before anything is installed.
import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getVersion } from "@tauri-apps/api/app";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { version as PACKAGE_VERSION } from "../package.json";

export const RELEASES_URL = "https://github.com/divyanshurai27/TrueSpecyLap/releases/latest";
const AUTO_KEY = "truespecylap.autoUpdate";
/** "Later" snoozes one version for a day; it used to hide it for good ("dismissedVersion"). */
const SNOOZE_KEY = "truespecylap.snoozedUpdate";
const SNOOZE_MS = 24 * 60 * 60 * 1000;
/** While the app stays open it checks again this often. */
const RECHECK_MS = 6 * 60 * 60 * 1000;

function snoozed(version: string): boolean {
  try {
    const s = JSON.parse(localStorage.getItem(SNOOZE_KEY) ?? "null") as { version: string; until: number } | null;
    return !!s && s.version === version && Date.now() < s.until;
  } catch {
    return false;
  }
}
const inTauri = "__TAURI_INTERNALS__" in window;

export type UpdateState =
  | { kind: "idle" }
  | { kind: "checking" }
  | { kind: "upToDate" }
  | { kind: "available"; version: string; notes: string }
  | { kind: "downloading"; version: string; percent: number | null }
  | { kind: "error"; message: string };

export function useUpdater() {
  const [state, setState] = useState<UpdateState>({ kind: "idle" });
  const current = useRef(state);
  current.current = state;
  const [update, setUpdate] = useState<Update | null>(null);
  const [version, setVersion] = useState("");
  const [installKind, setInstallKind] = useState<"installed" | "portable">("portable");
  const [autoUpdate, setAutoUpdateState] = useState(localStorage.getItem(AUTO_KEY) !== "off");

  const setAutoUpdate = (on: boolean) => {
    localStorage.setItem(AUTO_KEY, on ? "on" : "off");
    setAutoUpdateState(on);
  };

  /** `manual` shows "up to date" and errors, and ignores a snoozed version. */
  const runCheck = useCallback(async (manual: boolean) => {
    if (!inTauri) return;
    // A background re-check never interrupts an offer on screen or a download in progress.
    if (!manual && current.current.kind !== "idle") return;
    setState({ kind: "checking" });
    try {
      const found = await check();
      if (!found || (!manual && snoozed(found.version))) {
        setState(manual ? { kind: "upToDate" } : { kind: "idle" });
        return;
      }
      setUpdate(found);
      setState({ kind: "available", version: found.version, notes: found.body ?? "" });
    } catch (e) {
      // Offline or GitHub unreachable: stay quiet on automatic checks; the next one retries.
      setState(manual ? { kind: "error", message: String(e) } : { kind: "idle" });
    }
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    getVersion().then(setVersion);
    invoke<"installed" | "portable">("install_kind").then(setInstallKind);
  }, []);

  useEffect(() => {
    if (!inTauri || !autoUpdate) return;
    localStorage.removeItem("truespecylap.dismissedVersion"); // the old, permanent "Later"
    const first = setTimeout(() => runCheck(false), 3000);
    const again = setInterval(() => runCheck(false), RECHECK_MS);
    return () => {
      clearTimeout(first);
      clearInterval(again);
    };
  }, [autoUpdate, runCheck]);

  const install = useCallback(async () => {
    if (installKind === "portable") {
      // Only this repository's pages may be opened (capabilities/default.json).
      try {
        await openUrl(RELEASES_URL);
      } catch (e) {
        setState({ kind: "error", message: String(e) });
      }
      return;
    }
    if (!update) return;
    let total = 0;
    let done = 0;
    setState({ kind: "downloading", version: update.version, percent: null });
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") total = event.data.contentLength ?? 0;
        if (event.event === "Progress") {
          done += event.data.chunkLength;
          setState({
            kind: "downloading",
            version: update.version,
            percent: total ? Math.min(100, Math.round((done / total) * 100)) : null,
          });
        }
      });
      // On Windows the installer closes and restarts the app itself; this covers the rest.
      await relaunch();
    } catch (e) {
      setState({ kind: "error", message: String(e) });
    }
  }, [installKind, update]);

  const dismiss = useCallback(() => {
    if (state.kind === "available")
      localStorage.setItem(SNOOZE_KEY, JSON.stringify({ version: state.version, until: Date.now() + SNOOZE_MS }));
    setState({ kind: "idle" });
  }, [state]);

  return {
    state,
    version,
    installKind,
    autoUpdate,
    setAutoUpdate,
    checkNow: () => runCheck(true),
    install,
    dismiss,
  };
}

export type Updater = ReturnType<typeof useUpdater>;

/** Thin bar above the page content; shows nothing when there is nothing to say. */
export function UpdateBanner({ u }: { u: Updater }) {
  const s = u.state;
  if (s.kind === "available") {
    return (
      <div className="update-bar">
        <span className="update-dot" />
        <span className="update-text">
          <strong>TrueSpecyLap {s.version} is available.</strong>{" "}
          {s.notes && <span className="muted">{firstLine(s.notes)}</span>}
        </span>
        <button className="btn primary small-btn" onClick={u.install}>
          {u.installKind === "installed" ? "Update and restart" : "Download"}
        </button>
        <button className="btn small-btn" onClick={u.dismiss}>
          Later
        </button>
      </div>
    );
  }
  if (s.kind === "downloading") {
    return (
      <div className="update-bar">
        <span className="update-text">
          <strong>Updating to {s.version}…</strong>{" "}
          <span className="muted">{s.percent === null ? "Downloading" : `${s.percent}%`}</span>
        </span>
        <div className="update-progress">
          <div style={{ width: `${s.percent ?? 15}%` }} />
        </div>
      </div>
    );
  }
  if (s.kind === "upToDate") {
    return (
      <div className="update-bar ok">
        <span className="update-text">You have the latest version.</span>
        <button className="btn small-btn" onClick={u.dismiss}>
          OK
        </button>
      </div>
    );
  }
  if (s.kind === "error") {
    return (
      <div className="update-bar err">
        <span className="update-text">
          {/open/i.test(s.message) && /url/i.test(s.message)
            ? `Could not open the download page. Go to ${RELEASES_URL.replace("https://", "")} in your browser.`
            : "Could not check for updates. Check the internet connection and try again."}
        </span>
        <button className="btn small-btn" onClick={u.dismiss}>
          OK
        </button>
      </div>
    );
  }
  return null;
}

/** Sidebar block: version, auto-update switch, manual check. */
export function UpdateSettings({ u }: { u: Updater }) {
  return (
    <div className="update-settings">
      <label className="switch-row">
        <span>Auto-update</span>
        <input
          type="checkbox"
          role="switch"
          checked={u.autoUpdate}
          onChange={(e) => u.setAutoUpdate(e.target.checked)}
        />
        <span className="switch" aria-hidden />
      </label>
      <button className="link small" onClick={u.checkNow} disabled={u.state.kind === "checking"}>
        {u.state.kind === "checking" ? "Checking…" : "Check for updates"}
      </button>
      <span className="foot-version">
        Version {u.version || PACKAGE_VERSION}
        {u.installKind === "portable" ? " · portable" : ""}
      </span>
    </div>
  );
}

function firstLine(text: string) {
  const line = text.split("\n").find((l) => l.trim()) ?? "";
  return line.replace(/^#+\s*/, "").slice(0, 120);
}
