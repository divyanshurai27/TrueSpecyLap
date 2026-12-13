import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { startGpuLoad } from "./gpuLoad";
import { LogoMark } from "./icons";

let started = false;

/** The small window that runs the GPU load. Closing it stops the test. */
export function GpuLoadWindow() {
  const [status, setStatus] = useState<{ gpu?: string; error?: string }>({});

  useEffect(() => {
    if (started) return; // StrictMode mounts twice in development
    started = true;
    startGpuLoad().then(
      (load) => {
        setStatus({ gpu: load.description });
        load.lost.then((message) => {
          if (!message) return;
          setStatus({ error: "The graphics driver reset the GPU." });
          invoke("gpu_load_failed", { kind: "lost", message });
        });
      },
      (e) => {
        const message = String(e).includes("NO_WEBGPU") ? "WebGPU is not available" : String(e);
        setStatus({ error: message });
        invoke("gpu_load_failed", { kind: "unsupported", message });
      },
    );
  }, []);

  return (
    <div className="load-window">
      <LogoMark size={40} />
      <h1>{status.error ? "GPU test stopped" : "GPU test running"}</h1>
      {status.error ? (
        <p className="error-text">{status.error}</p>
      ) : (
        <>
          <div className="load-bars" aria-hidden>
            {Array.from({ length: 12 }, (_, i) => (
              <span key={i} style={{ animationDelay: `${i * 0.08}s` }} />
            ))}
          </div>
          <p className="muted small">
            The graphics card is at full load. Results show in the TrueSpecyLap window.
            <br />
            Close this window to stop the test.
          </p>
        </>
      )}
    </div>
  );
}
