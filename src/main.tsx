import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

// When the window comes back (restore, alt-tab, unlock), make WebView2 rebuild
// its layers so nothing is left blank.
const repaint = () => {
  const h = document.documentElement;
  h.classList.add("repaint");
  requestAnimationFrame(() => requestAnimationFrame(() => h.classList.remove("repaint")));
};
document.addEventListener("visibilitychange", () => { if (!document.hidden) repaint(); });
window.addEventListener("focus", repaint);
window.addEventListener("resize", repaint);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode><App /></React.StrictMode>,
);
