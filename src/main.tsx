import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { behaveLikeAnApp } from "./lib/app-behaviour";
import { followTheme } from "./lib/preferences";
import "./index.css";

behaveLikeAnApp();
followTheme();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
