import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import { GpuLoadWindow } from "./GpuLoadWindow";
import "./App.css";

// Dev-only: `?theme=dark` / `?theme=light` sets the theme for screenshots.
if (import.meta.env.DEV) {
  const t = new URLSearchParams(location.search).get("theme");
  if (t === "dark" || t === "light") localStorage.setItem("truespecylap.theme", t);
}

// The GPU test window (#gpu-load or #gpu-load-dark) has its own browser profile, so
// the app passes the theme in the URL.
const gpuWindow = location.hash.startsWith("#gpu-load");

// Apply the saved theme before the first paint to avoid a white flash.
document.documentElement.dataset.theme = gpuWindow
  ? location.hash.endsWith("-dark") ? "dark" : "light"
  : localStorage.getItem("truespecylap.theme") === "dark" ? "dark" : "light";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    {gpuWindow ? <GpuLoadWindow /> : <App />}
  </StrictMode>,
);
