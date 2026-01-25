/// <reference types="vite/client" />

/**
 * Environment variable type definitions for Vite
 */
interface ImportMetaEnv {
  /** API URL for backend services (optional in Tauri) */
  readonly VITE_API_URL?: string;
  /** Log level for application logging */
  readonly VITE_LOG_LEVEL?: "debug" | "info" | "warn" | "error";
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

/**
 * Tauri-specific global type augmentations
 */
declare global {
  interface Window {
    /** Tauri API object, present when running in Tauri context */
    __TAURI__?: {
      /** Invoke a Tauri command */
      invoke: (cmd: string, args?: object) => Promise<unknown>;
      /** Event handling API */
      event: {
        /** Listen for events from the Rust backend */
        listen: (
          event: string,
          handler: (event: { payload: unknown }) => void
        ) => Promise<() => void>;
      };
    };
  }
}
