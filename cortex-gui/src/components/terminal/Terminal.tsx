import { onMount, onCleanup, type Component } from "solid-js";
import { Terminal as XTerm } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";
import "@xterm/xterm/css/xterm.css";

/**
 * Props for the Terminal component
 */
interface TerminalProps {
  /** Unique identifier for this terminal instance */
  id: string;
  /** Callback invoked when user inputs data */
  onData?: (data: string) => void;
  /** Callback invoked when terminal is resized */
  onResize?: (cols: number, rows: number) => void;
  /** External ref to access terminal write methods */
  ref?: (api: TerminalAPI) => void;
}

/**
 * Public API exposed by the Terminal component
 */
export interface TerminalAPI {
  /** Write data to the terminal */
  write: (data: string) => void;
  /** Write a line to the terminal */
  writeln: (data: string) => void;
  /** Clear the terminal */
  clear: () => void;
  /** Focus the terminal */
  focus: () => void;
}

/**
 * Terminal theme configuration matching the Cortex GUI dark theme
 * Colors are derived from tailwind config and index.css CSS variables
 */
const TERMINAL_THEME = {
  background: "#0a0a0a",
  foreground: "#fafafa",
  cursor: "#fafafa",
  cursorAccent: "#0a0a0a",
  selectionBackground: "rgba(59, 130, 246, 0.4)",
  selectionForeground: undefined,
  selectionInactiveBackground: "rgba(59, 130, 246, 0.2)",
  black: "#0a0a0a",
  red: "#ef4444",
  green: "#22c55e",
  yellow: "#f59e0b",
  blue: "#3b82f6",
  magenta: "#a855f7",
  cyan: "#06b6d4",
  white: "#fafafa",
  brightBlack: "#525252",
  brightRed: "#f87171",
  brightGreen: "#4ade80",
  brightYellow: "#fbbf24",
  brightBlue: "#60a5fa",
  brightMagenta: "#c084fc",
  brightCyan: "#22d3ee",
  brightWhite: "#ffffff",
} as const;

/**
 * Terminal font configuration
 */
const TERMINAL_FONT_CONFIG = {
  fontFamily: '"JetBrains Mono", "Fira Code", "Consolas", monospace',
  fontSize: 14,
  lineHeight: 1.2,
} as const;

/**
 * Terminal component that wraps xterm.js for Solid.js
 * Provides a full-featured terminal emulator with WebGL rendering support
 */
export const Terminal: Component<TerminalProps> = (props) => {
  let containerRef: HTMLDivElement | undefined;
  let terminal: XTerm | null = null;
  let fitAddon: FitAddon | null = null;
  let webglAddon: WebglAddon | null = null;
  let resizeObserver: ResizeObserver | null = null;

  /**
   * Writes data to the terminal if initialized
   */
  const write = (data: string): void => {
    if (terminal) {
      terminal.write(data);
    }
  };

  /**
   * Writes a line to the terminal if initialized
   */
  const writeln = (data: string): void => {
    if (terminal) {
      terminal.writeln(data);
    }
  };

  /**
   * Clears the terminal if initialized
   */
  const clear = (): void => {
    if (terminal) {
      terminal.clear();
    }
  };

  /**
   * Focuses the terminal if initialized
   */
  const focus = (): void => {
    if (terminal) {
      terminal.focus();
    }
  };

  /**
   * Handles terminal resize by fitting to container and notifying parent
   */
  const handleResize = (): void => {
    if (!fitAddon || !terminal) return;

    try {
      fitAddon.fit();
      props.onResize?.(terminal.cols, terminal.rows);
    } catch {
      // Resize can fail if container has zero dimensions
      // This is expected during rapid resizing or hidden state
    }
  };

  /**
   * Attempts to load WebGL addon for better performance
   * Falls back gracefully to canvas renderer if WebGL is unavailable
   */
  const tryLoadWebGL = (): void => {
    if (!terminal) return;

    try {
      webglAddon = new WebglAddon();
      webglAddon.onContextLoss(() => {
        // Handle WebGL context loss by disposing and falling back to canvas
        webglAddon?.dispose();
        webglAddon = null;
      });
      terminal.loadAddon(webglAddon);
    } catch {
      // WebGL not available, canvas renderer will be used
      webglAddon = null;
    }
  };

  /**
   * Displays the initial welcome message in the terminal
   * This is a mock implementation until the PTY backend is available
   */
  const displayWelcomeMessage = (): void => {
    if (!terminal) return;

    terminal.writeln("\x1b[36m╔══════════════════════════════════════════╗\x1b[0m");
    terminal.writeln(
      "\x1b[36m║\x1b[0m         \x1b[1mCortex Terminal\x1b[0m                  \x1b[36m║\x1b[0m"
    );
    terminal.writeln("\x1b[36m╚══════════════════════════════════════════╝\x1b[0m");
    terminal.writeln("");
    terminal.writeln("\x1b[90mType 'help' for available commands.\x1b[0m");
    terminal.writeln("");
    terminal.write("$ ");
  };

  onMount(() => {
    if (!containerRef) return;

    // Initialize xterm.js instance
    terminal = new XTerm({
      fontFamily: TERMINAL_FONT_CONFIG.fontFamily,
      fontSize: TERMINAL_FONT_CONFIG.fontSize,
      lineHeight: TERMINAL_FONT_CONFIG.lineHeight,
      cursorBlink: true,
      cursorStyle: "block",
      allowProposedApi: true,
      theme: TERMINAL_THEME,
      convertEol: true,
      scrollback: 10000,
      tabStopWidth: 4,
    });

    // Initialize and load fit addon for automatic resizing
    fitAddon = new FitAddon();
    terminal.loadAddon(fitAddon);

    // Attempt to load WebGL addon for better performance
    tryLoadWebGL();

    // Open terminal in container element
    terminal.open(containerRef);

    // Initial fit after opening
    requestAnimationFrame(() => {
      handleResize();
    });

    // Handle user input - capture callback reference to avoid reactivity warning
    const onDataCallback = props.onData;
    terminal.onData((data) => {
      onDataCallback?.(data);
    });

    // Setup resize observer for automatic fit
    resizeObserver = new ResizeObserver(() => {
      requestAnimationFrame(() => {
        handleResize();
      });
    });
    resizeObserver.observe(containerRef);

    // Display welcome message (mock - will be replaced by PTY backend)
    displayWelcomeMessage();

    // Expose API to parent component
    props.ref?.({
      write,
      writeln,
      clear,
      focus,
    });
  });

  onCleanup(() => {
    // Cleanup resize observer
    if (resizeObserver) {
      resizeObserver.disconnect();
      resizeObserver = null;
    }

    // Cleanup WebGL addon
    if (webglAddon) {
      webglAddon.dispose();
      webglAddon = null;
    }

    // Cleanup fit addon
    if (fitAddon) {
      fitAddon.dispose();
      fitAddon = null;
    }

    // Cleanup terminal instance
    if (terminal) {
      terminal.dispose();
      terminal = null;
    }
  });

  return (
    <div
      ref={containerRef}
      class="h-full w-full min-h-[200px] bg-[#0a0a0a]"
      style={{ padding: "8px" }}
      data-terminal-id={props.id}
      role="application"
      aria-label={`Terminal ${props.id}`}
    />
  );
};
