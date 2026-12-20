import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "./index.css";
import App from "./App";

// Snapshot hook: ?still freezes animations so headless screenshots show final frames.
if (new URLSearchParams(window.location.search).has("still")) {
  document.documentElement.classList.add("still");
}

/* Measure the native thin scrollbar once so page scrollers can keep content on the gutter
   (see .px-page in index.css). Prototype-only: Slint scrollbars overlay the content. */
function measureScrollbar() {
  const probe = document.createElement("div");
  probe.className = "page-scroll";
  probe.style.cssText = "position:absolute;top:-999px;width:100px;height:100px;overflow-y:scroll";
  document.body.appendChild(probe);
  const w = probe.offsetWidth - probe.clientWidth;
  probe.remove();
  document.documentElement.style.setProperty("--sbw", `${w}px`);
}
measureScrollbar();

const root = document.getElementById("root");
if (!root) throw new Error("Root element #root is missing");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
