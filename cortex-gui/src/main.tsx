/* @refresh reload */
import { render } from "solid-js/web";
import { ErrorBoundary } from "./components/common/ErrorBoundary";
import App from "./App";
import "./index.css";
import { STORAGE_KEYS } from "./lib/constants";

const root = document.getElementById("root");

if (!root) {
  throw new Error("Root element not found");
}

// Initialize theme from storage before render to prevent flash of wrong theme
const theme = localStorage.getItem(STORAGE_KEYS.THEME) || "system";
if (
  theme === "dark" ||
  (theme === "system" && window.matchMedia("(prefers-color-scheme: dark)").matches)
) {
  document.documentElement.classList.add("dark");
}

render(
  () => (
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  ),
  root
);
