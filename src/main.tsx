import { StrictMode, lazy, Suspense } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

const report = (level: string, message: string) => void invoke("frontend_log", { level, message }).catch(() => {});
window.addEventListener("error", (e) => report("error", `${e.message} @ ${e.filename}:${e.lineno}`));
window.addEventListener("unhandledrejection", (e) => report("unhandled", String(e.reason?.stack ?? e.reason)));

// One bundle, three windows: route by window label.
const views = {
  pet: lazy(() => import("./pet/PetApp")),
  settings: lazy(() => import("./settings/SettingsApp")),
};
const label = getCurrentWindow().label as keyof typeof views;
const View = views[label] ?? views.pet;

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Suspense fallback={null}>
      <View />
    </Suspense>
  </StrictMode>,
);

