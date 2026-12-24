import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { behaveLikeAnApp } from "./lib/app-behaviour";
import "./index.css";

behaveLikeAnApp();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
