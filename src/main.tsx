import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";
import "./App.css";

// Dev-only: `?theme=dark` / `?theme=light` sets the theme for screenshots.
if (import.meta.env.DEV) {
  const t = new URLSearchParams(location.search).get("theme");
  if (t === "dark" || t === "light") localStorage.setItem("truespecylap.theme", t);
}

// Apply the saved theme before the first paint to avoid a white flash.
document.documentElement.dataset.theme =
  localStorage.getItem("truespecylap.theme") === "dark" ? "dark" : "light";

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
