import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CheckResult, ScanReport } from "./types";
import { STATUS_LABEL } from "./CheckRow";
import {
  IconCamera,
  IconKeyboard,
  IconMic,
  IconPlay,
  IconScreen,
  IconSpeaker,
  IconUsb,
  StatusGlyph,
} from "./icons";

const inTauri = "__TAURI_INTERNALS__" in window;

type Outcome = "ok" | "problem" | "missing";
type Done = (outcome: Outcome, note?: string) => void;

const CHECKS: {
  id: string;
  title: string;
  text: string;
  icon: () => ReactNode;
  Test: (p: { onDone: Done }) => ReactNode;
}[] = [
  { id: "test-screen", title: "Screen", text: "Full-screen colours reveal dead pixels and light leaks.", icon: IconScreen, Test: ScreenTest },
  { id: "test-keyboard", title: "Keyboard", text: "Press every key; each one lights up when it works.", icon: IconKeyboard, Test: KeyboardTest },
  { id: "test-speakers", title: "Speakers", text: "A short sound from the left, the right, then both.", icon: IconSpeaker, Test: SpeakerTest },
  { id: "test-mic", title: "Microphone", text: "Speak and watch the level move. Nothing is recorded.", icon: IconMic, Test: MicTest },
  { id: "test-camera", title: "Camera", text: "A live preview. Nothing is saved.", icon: IconCamera, Test: CameraTest },
  { id: "test-usb", title: "USB ports", text: "Plug a pen drive into each port, one at a time.", icon: IconUsb, Test: UsbTest },
];

/** The hands-on checks section on the Tests page. */
export function ManualTests(props: { report: ScanReport; busy: boolean; onReport: (r: ScanReport) => void }) {
  // Dev-only: #tests-manual-<id> opens that check, for designing the screens.
  const [open, setOpen] = useState<string | null>(() =>
    !inTauri && import.meta.env.DEV && location.hash.startsWith("#tests-manual-")
      ? location.hash.slice("#tests-manual-".length)
      : null,
  );
  const [error, setError] = useState<string | null>(null);
  const check = CHECKS.find((c) => c.id === open);

  async function record(id: string, outcome: Outcome, note = "") {
    setOpen(null);
    try {
      props.onReport(
        inTauri
          ? await invoke<ScanReport>("apply_manual", { id, outcome, note })
          : devApply(props.report, id, outcome, note),
      );
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <section className="card test-card">
      <div className="test-head">
        <div className="test-title">
          <h2 className="card-title">Hands-on checks</h2>
          <p className="muted small">
            Quick checks only you can do: look, listen and press. Each takes under a minute.
          </p>
        </div>
      </div>
      {error && <div className="notice fail">{error}</div>}
      <ul className="manual-list">
        {CHECKS.map((c) => {
          const result = props.report.checks.find((r) => r.id === c.id);
          const ran = result && result.status !== "notTested";
          return (
            <li key={c.id}>
              <span className="group-icon">
                <c.icon />
              </span>
              <span className="manual-text">
                <strong>{c.title}</strong>
                <span className="muted small">{c.text}</span>
              </span>
              {ran && <ResultChip check={result} />}
              <button className="btn" disabled={props.busy} onClick={() => setOpen(c.id)}>
                {ran ? "Check again" : "Start"}
              </button>
            </li>
          );
        })}
      </ul>
      {check && (
        <Modal title={check.title} onClose={() => setOpen(null)}>
          <check.Test onDone={(o, n) => record(check.id, o, n)} />
        </Modal>
      )}
    </section>
  );
}

function ResultChip({ check }: { check: CheckResult }) {
  return (
    <span className={`chip ${check.status}`} title={check.detail}>
      <StatusGlyph status={check.status} size={14} />
      {check.status === "pass" ? "Works" : check.status === "info" ? check.value : STATUS_LABEL[check.status]}
    </span>
  );
}

function Modal(props: { title: string; onClose: () => void; children: ReactNode }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && props.onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [props]);
  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && props.onClose()}>
      <div className="modal card" role="dialog" aria-modal="true" aria-label={props.title}>
        <div className="modal-head">
          <h2 className="card-title">{props.title}</h2>
          <button className="icon-btn" aria-label="Close" onClick={props.onClose}>
            ×
          </button>
        </div>
        {props.children}
      </div>
    </div>
  );
}

function Answer(props: { ok: string; problem: string; onDone: Done; note?: () => string; okDisabled?: boolean }) {
  return (
    <div className="modal-actions">
      <button className="btn" onClick={() => props.onDone("problem", props.note?.())}>
        {props.problem}
      </button>
      <button className="btn primary" disabled={props.okDisabled} onClick={() => props.onDone("ok", props.note?.())}>
        {props.ok}
      </button>
    </div>
  );
}

// ------------------------------------------------------------------ screen

const COLOURS = [
  { name: "black", css: "#000" },
  { name: "white", css: "#fff" },
  { name: "red", css: "#f00" },
  { name: "green", css: "#0f0" },
  { name: "blue", css: "#00f" },
  { name: "grey", css: "#808080" },
];

async function setFullscreen(on: boolean) {
  if (!inTauri) return;
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  await getCurrentWindow().setFullscreen(on);
}

function ScreenTest({ onDone }: { onDone: Done }) {
  const [step, setStep] = useState<number | null>(null);
  const [asked, setAsked] = useState(false);

  useEffect(() => {
    if (step === null) return;
    const next = () => setStep((s) => (s === null || s + 1 >= COLOURS.length ? null : s + 1));
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") setStep(null);
      else if (["ArrowRight", " ", "Enter"].includes(e.key)) next();
      else if (e.key === "ArrowLeft") setStep((s) => Math.max(0, (s ?? 0) - 1));
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("click", next, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("click", next, true);
    };
  }, [step !== null]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (step === null && asked) setFullscreen(false);
  }, [step, asked]);
  // Never leave the window full screen if the check is closed half-way.
  useEffect(() => () => void setFullscreen(false), []);

  function begin() {
    setAsked(true);
    setFullscreen(true).finally(() => setStep(0));
  }

  if (step !== null) {
    return (
      <div className="colour-fill" style={{ background: COLOURS[step].css }}>
        {step === 0 && (
          <span className="colour-hint">
            Look closely for dots of another colour. Click or press → for the next colour, Esc to stop.
          </span>
        )}
      </div>
    );
  }

  return (
    <div className="modal-body">
      <p>
        The screen fills with {COLOURS.length} colours, one at a time: {COLOURS.map((c) => c.name).join(", ")}.
      </p>
      <ul className="tips">
        <li>On each colour, look for tiny dots that stay a different colour (dead or stuck pixels).</li>
        <li>On black, look at the edges for bright patches (backlight bleed). A dim room helps.</li>
        <li>Clean the screen first: dust can look like a dead pixel.</li>
      </ul>
      {!asked ? (
        <div className="modal-actions">
          <button className="btn primary" onClick={begin}>
            <IconPlay /> Show colours
          </button>
        </div>
      ) : (
        <>
          <p className="strong">Did you see any dots or bright patches?</p>
          <div className="modal-actions">
            <button className="btn" onClick={begin}>
              Show again
            </button>
            <button className="btn" onClick={() => onDone("problem")}>
              I saw a problem
            </button>
            <button className="btn primary" onClick={() => onDone("ok")}>
              Screen looks fine
            </button>
          </div>
        </>
      )}
    </div>
  );
}

// ------------------------------------------------------------------ keyboard

type Key = [code: string, label: string, width?: number];
const K = (codes: string, prefix = "Key"): Key[] => codes.split("").map((c) => [`${prefix}${c}`, c]);
const ROWS: Key[][] = [
  [["Escape", "Esc"], ...Array.from({ length: 12 }, (_, i): Key => [`F${i + 1}`, `F${i + 1}`]), ["Delete", "Del", 1.2]],
  [["Backquote", "`"], ...K("1234567890", "Digit"), ["Minus", "-"], ["Equal", "="], ["Backspace", "Backspace", 2]],
  [["Tab", "Tab", 1.5], ...K("QWERTYUIOP"), ["BracketLeft", "["], ["BracketRight", "]"], ["Backslash", "\\", 1.5]],
  [["CapsLock", "Caps", 1.8], ...K("ASDFGHJKL"), ["Semicolon", ";"], ["Quote", "'"], ["Enter", "Enter", 2.2]],
  [["ShiftLeft", "Shift", 2.3], ...K("ZXCVBNM"), ["Comma", ","], ["Period", "."], ["Slash", "/"], ["ShiftRight", "Shift", 2.7]],
  [["ControlLeft", "Ctrl", 1.3], ["MetaLeft", "Win", 1.2], ["AltLeft", "Alt", 1.2], ["Space", "Space", 5.6], ["AltRight", "Alt", 1.2], ["ControlRight", "Ctrl", 1.3], ["ArrowLeft", "←"], ["ArrowUp", "↑"], ["ArrowDown", "↓"], ["ArrowRight", "→"]],
];
/** The Windows key opens the Start menu, so it is shown but not required. */
const OPTIONAL = new Set(["MetaLeft"]);
const REQUIRED = ROWS.flat().filter(([c]) => !OPTIONAL.has(c));
const LAYOUT = new Set(ROWS.flat().map(([c]) => c));

function KeyboardTest({ onDone }: { onDone: Done }) {
  const [pressed, setPressed] = useState<Set<string>>(new Set());
  const [down, setDown] = useState<string | null>(null);

  useEffect(() => {
    const onDown = (e: KeyboardEvent) => {
      if (!e.code) return;
      // Stop the key doing anything else (Tab moving focus, F5 reloading, Space scrolling…).
      e.preventDefault();
      e.stopPropagation();
      setDown(e.code);
      setPressed((p) => (p.has(e.code) ? p : new Set(p).add(e.code)));
    };
    // Print Screen only sends key-up.
    const onUp = (e: KeyboardEvent) => {
      if (e.code === "PrintScreen") setPressed((p) => new Set(p).add(e.code));
      setDown(null);
    };
    window.addEventListener("keydown", onDown, true);
    window.addEventListener("keyup", onUp, true);
    return () => {
      window.removeEventListener("keydown", onDown, true);
      window.removeEventListener("keyup", onUp, true);
    };
  }, []);

  const done = REQUIRED.filter(([c]) => pressed.has(c)).length;
  const missing = REQUIRED.filter(([c]) => !pressed.has(c)).map(([, l]) => l);
  const extra = [...pressed].filter((c) => !LAYOUT.has(c));
  const note = () =>
    `${done} of ${REQUIRED.length} keys responded.` + (missing.length ? ` Not pressed or not working: ${missing.join(" ")}.` : "");

  return (
    <div className="modal-body">
      <p>
        Press every key once. Keys turn green when they work.{" "}
        <span className="muted">While this is open, keys only light up here (Esc too); close it with ×.</span>
      </p>
      <div className="kb" aria-label="Keyboard">
        {ROWS.map((row, i) => (
          <div className="kb-row" key={i}>
            {row.map(([code, label, w]) => (
              <span
                key={code}
                className={`kb-key ${pressed.has(code) ? "on" : ""} ${down === code ? "down" : ""} ${OPTIONAL.has(code) ? "optional" : ""}`}
                style={{ flexGrow: w ?? 1 }}
              >
                {label}
              </span>
            ))}
          </div>
        ))}
      </div>
      <p className="muted small">
        <strong className="kb-count">
          {done} of {REQUIRED.length} keys
        </strong>
        {extra.length > 0 && <> · also detected: {extra.join(", ")}</>}
        <br />
        If F1–F12 change volume or brightness instead, hold Fn while pressing them. The Win key is optional.
      </p>
      {/* "All keys work" needs most keys pressed, so the result means something. Some
          leeway, because F1–F12 often need Fn on laptops. */}
      <Answer
        ok="All keys work"
        problem="Some keys don't work"
        onDone={onDone}
        note={note}
        okDisabled={done < Math.ceil(REQUIRED.length * 0.8)}
      />
    </div>
  );
}

// ------------------------------------------------------------------ speakers

function beep(ctx: AudioContext, pan: number) {
  const panner = new StereoPannerNode(ctx, { pan });
  panner.connect(ctx.destination);
  [0, 0.25, 0.5].forEach((at, i) => {
    const t = ctx.currentTime + at;
    const osc = new OscillatorNode(ctx, { type: "sine", frequency: [523, 659, 784][i] });
    const gain = new GainNode(ctx, { gain: 0 });
    // Moderate volume with a soft attack and release: no clicks, nothing harsh.
    gain.gain.linearRampToValueAtTime(0.25, t + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.001, t + 0.22);
    osc.connect(gain).connect(panner);
    osc.start(t);
    osc.stop(t + 0.24);
  });
}

function SpeakerTest({ onDone }: { onDone: Done }) {
  const ctx = useRef<AudioContext | null>(null);
  const [played, setPlayed] = useState<Set<string>>(new Set());
  useEffect(() => () => void ctx.current?.close(), []);
  const play = (side: string, pan: number) => {
    ctx.current ??= new AudioContext();
    beep(ctx.current, pan);
    setPlayed((p) => new Set(p).add(side));
  };
  return (
    <div className="modal-body">
      <p>Unplug headphones and set the volume to about half. Then play each side.</p>
      <div className="sound-buttons">
        <button className="btn" onClick={() => play("left", -1)}>
          <IconSpeaker /> Left
        </button>
        <button className="btn" onClick={() => play("right", 1)}>
          <IconSpeaker /> Right
        </button>
        <button className="btn" onClick={() => play("both", 0)}>
          <IconSpeaker /> Both
        </button>
      </div>
      <p className="strong">Did the left sound come only from the left, and the right only from the right, clearly?</p>
      <Answer
        ok="Both speakers work"
        problem="Silent, crackling or wrong side"
        onDone={onDone}
        okDisabled={!(played.has("left") && played.has("right"))}
      />
    </div>
  );
}

// ------------------------------------------------------------------ microphone and camera

function useMedia(kind: "audio" | "video") {
  const [stream, setStream] = useState<MediaStream | null>(null);
  const [error, setError] = useState<"missing" | "denied" | "other" | null>(null);
  useEffect(() => {
    let s: MediaStream | null = null;
    let cancelled = false;
    navigator.mediaDevices
      ?.getUserMedia(kind === "audio" ? { audio: true } : { video: true })
      .then(
        (got) => {
          if (cancelled) return got.getTracks().forEach((t) => t.stop());
          s = got;
          setStream(got);
        },
        (e: DOMException) =>
          setError(e.name === "NotFoundError" || e.name === "OverconstrainedError" ? "missing" : e.name === "NotAllowedError" ? "denied" : "other"),
      ) ?? setError("other");
    // Turn the device off as soon as the check closes.
    return () => {
      cancelled = true;
      s?.getTracks().forEach((t) => t.stop());
    };
  }, [kind]);
  return { stream, error };
}

function MediaError({ kind, error, onDone }: { kind: string; error: string; onDone: Done }) {
  if (error === "missing")
    return (
      <div className="modal-body">
        <p>Windows did not find a {kind} on this laptop.</p>
        <div className="modal-actions">
          <button className="btn primary" onClick={() => onDone("missing")}>
            Record "no {kind} found"
          </button>
        </div>
      </div>
    );
  return (
    <div className="modal-body">
      <p>
        {error === "denied"
          ? `Access to the ${kind} was blocked. Allow it when asked, and check Windows Settings > Privacy & security > ${kind === "camera" ? "Camera" : "Microphone"}.`
          : `The ${kind} could not be started. Another app may be using it.`}
      </p>
      <div className="modal-actions">
        <button className="btn" onClick={() => onDone("problem")}>
          The {kind} doesn't work
        </button>
      </div>
    </div>
  );
}

function MicTest({ onDone }: { onDone: Done }) {
  const { stream, error } = useMedia("audio");
  const [level, setLevel] = useState(0);
  const [heard, setHeard] = useState(false);

  useEffect(() => {
    if (!stream) return;
    const ctx = new AudioContext();
    const analyser = new AnalyserNode(ctx, { fftSize: 1024 });
    ctx.createMediaStreamSource(stream).connect(analyser);
    const data = new Float32Array(analyser.fftSize);
    let raf = 0;
    const tick = () => {
      analyser.getFloatTimeDomainData(data);
      const rms = Math.sqrt(data.reduce((s, v) => s + v * v, 0) / data.length);
      const l = Math.min(1, rms * 6);
      setLevel(l);
      if (l > 0.25) setHeard(true);
      raf = requestAnimationFrame(tick);
    };
    tick();
    return () => {
      cancelAnimationFrame(raf);
      ctx.close();
    };
  }, [stream]);

  if (error) return <MediaError kind="microphone" error={error} onDone={onDone} />;
  return (
    <div className="modal-body">
      <p>Say something or clap. The bar should jump. Nothing is recorded or saved.</p>
      <div className="meter" aria-label="Microphone level">
        <div style={{ width: `${level * 100}%` }} />
      </div>
      <p className={`small ${heard ? "pass-text" : "muted"}`}>
        {!stream ? "Starting the microphone…" : heard ? "✓ Sound picked up" : "Listening…"}
      </p>
      <Answer ok="Microphone works" problem="It doesn't pick up sound" onDone={onDone} okDisabled={!heard} />
    </div>
  );
}

function CameraTest({ onDone }: { onDone: Done }) {
  const { stream, error } = useMedia("video");
  const video = useRef<HTMLVideoElement>(null);
  useEffect(() => {
    if (video.current && stream) video.current.srcObject = stream;
  }, [stream]);

  if (error) return <MediaError kind="camera" error={error} onDone={onDone} />;
  return (
    <div className="modal-body">
      <div className="camera">
        <video ref={video} autoPlay muted playsInline />
        {!stream && <span className="muted">Starting the camera…</span>}
      </div>
      <p className="strong">Is the picture clear, bright enough and in normal colours?</p>
      <Answer ok="Picture looks fine" problem="No picture or a poor picture" onDone={onDone} okDisabled={!stream} />
    </div>
  );
}

// ------------------------------------------------------------------ USB

function UsbTest({ onDone }: { onDone: Done }) {
  const [events, setEvents] = useState<{ drive: string; at: string }[]>([]);
  const known = useRef<Set<string> | null>(null);

  useEffect(() => {
    let sim = 0;
    const read = async (): Promise<string[]> => {
      if (inTauri) return invoke<string[]>("drive_letters");
      sim++; // browser preview: a drive appears every few seconds
      return sim % 4 === 0 ? ["C:", "E:"] : ["C:"];
    };
    const poll = async () => {
      const now = new Set(await read());
      if (known.current) {
        for (const d of now)
          if (!known.current.has(d))
            setEvents((e) => [...e, { drive: d, at: new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" }) }]);
      }
      known.current = now;
    };
    poll();
    const t = setInterval(poll, 1000);
    return () => clearInterval(t);
  }, []);

  return (
    <div className="modal-body">
      <p>
        Plug a USB pen drive into each USB port, one at a time. Wait until it shows up below, then
        unplug it and move to the next port.
      </p>
      <ul className="usb-events">
        {events.length === 0 && <li className="muted">Waiting for a drive…</li>}
        {events.map((e, i) => (
          <li key={i}>
            <StatusGlyph status="pass" size={14} /> Port {i + 1}: drive {e.drive} detected <span className="muted">· {e.at}</span>
          </li>
        ))}
      </ul>
      <p className="muted small">USB-C ports need a USB-C drive or an adapter.</p>
      <Answer
        ok="Every port worked"
        problem="A port did not detect the drive"
        onDone={onDone}
        okDisabled={events.length === 0}
        note={() => `The drive was detected ${events.length} time${events.length === 1 ? "" : "s"}.`}
      />
    </div>
  );
}

// ------------------------------------------------------------------ browser preview

/** Browser preview only: mimics src-tauri/src/manual.rs. */
function devApply(report: ScanReport, id: string, outcome: Outcome, note: string): ScanReport {
  const status = outcome === "ok" ? "pass" : outcome === "missing" ? "info" : report.mode === "new" ? "fail" : "warning";
  const checks = report.checks.map((c) =>
    c.id === id
      ? { ...c, status, value: outcome === "ok" ? "Works" : outcome === "missing" ? "Not found" : "Problem found", detail: note || c.detail } as CheckResult
      : c,
  );
  return { ...report, checks };
}
