/**
 * Theme management module
 *
 * Provides reactive theme state management with system preference detection
 * and localStorage persistence. Supports 'light', 'dark', and 'system' themes.
 */

import { createSignal, createEffect, onCleanup } from "solid-js";
import { STORAGE_KEYS } from "./constants";

/** Available theme options */
export type Theme = "light" | "dark" | "system";

/** Resolved theme (never 'system', always 'light' or 'dark') */
export type ResolvedTheme = "light" | "dark";

/** Default theme when no preference is stored */
const DEFAULT_THEME: Theme = "system";

/** Signal for storing the current theme preference */
const [theme, setThemeSignal] = createSignal<Theme>(getInitialTheme());

/** Signal for the resolved theme (system resolved to actual value) */
const [resolvedTheme, setResolvedTheme] = createSignal<ResolvedTheme>(
  resolveTheme(getInitialTheme())
);

/**
 * Gets the initial theme from localStorage or returns default
 */
function getInitialTheme(): Theme {
  if (typeof window === "undefined") {
    return DEFAULT_THEME;
  }

  const stored = localStorage.getItem(STORAGE_KEYS.THEME);
  if (stored === "light" || stored === "dark" || stored === "system") {
    return stored;
  }

  return DEFAULT_THEME;
}

/**
 * Resolves the actual theme, converting 'system' to the user's preference
 */
function resolveTheme(currentTheme: Theme): ResolvedTheme {
  if (currentTheme === "system") {
    if (typeof window === "undefined") {
      return "light";
    }
    return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  }
  return currentTheme;
}

/**
 * Applies the resolved theme to the document
 */
function applyTheme(resolved: ResolvedTheme): void {
  if (typeof document === "undefined") {
    return;
  }

  const root = document.documentElement;
  if (resolved === "dark") {
    root.classList.add("dark");
  } else {
    root.classList.remove("dark");
  }
}

/**
 * Sets the theme and persists to localStorage
 */
export function setTheme(newTheme: Theme): void {
  setThemeSignal(newTheme);
  localStorage.setItem(STORAGE_KEYS.THEME, newTheme);

  const resolved = resolveTheme(newTheme);
  setResolvedTheme(resolved);
  applyTheme(resolved);
}

/**
 * Gets the current theme preference
 */
export function getTheme(): Theme {
  return theme();
}

/**
 * Gets the resolved theme (actual light/dark value)
 */
export function getResolvedTheme(): ResolvedTheme {
  return resolvedTheme();
}

/**
 * Toggles between light and dark themes
 * If currently on 'system', switches to the opposite of the resolved theme
 */
export function toggleTheme(): void {
  const current = theme();
  if (current === "system") {
    const resolved = resolvedTheme();
    setTheme(resolved === "dark" ? "light" : "dark");
  } else {
    setTheme(current === "dark" ? "light" : "dark");
  }
}

/**
 * Hook to initialize and manage theme system
 * Should be called once at the app root level
 *
 * Sets up:
 * - Initial theme application
 * - System preference change listener
 * - Reactive effects for theme changes
 */
export function useTheme(): {
  theme: () => Theme;
  resolvedTheme: () => ResolvedTheme;
  setTheme: (theme: Theme) => void;
  toggleTheme: () => void;
} {
  // Apply initial theme
  applyTheme(resolvedTheme());

  // Listen for system preference changes
  if (typeof window !== "undefined") {
    const mediaQuery = window.matchMedia("(prefers-color-scheme: dark)");

    const handleChange = (): void => {
      if (theme() === "system") {
        const resolved = resolveTheme("system");
        setResolvedTheme(resolved);
        applyTheme(resolved);
      }
    };

    mediaQuery.addEventListener("change", handleChange);
    onCleanup(() => mediaQuery.removeEventListener("change", handleChange));
  }

  // Sync theme changes
  createEffect(() => {
    const currentTheme = theme();
    const resolved = resolveTheme(currentTheme);
    setResolvedTheme(resolved);
    applyTheme(resolved);
  });

  return {
    theme,
    resolvedTheme,
    setTheme,
    toggleTheme,
  };
}
