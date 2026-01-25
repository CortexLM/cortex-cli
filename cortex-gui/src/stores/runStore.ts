import { createStore } from "solid-js/store";
import { invoke } from "@tauri-apps/api/core";

export type RunStatus = "stopped" | "starting" | "running" | "error";

interface RunState {
  status: RunStatus;
  sessionId: string | null;
  port: number | null;
  output: string[];
  error: string | null;
  command: string;
  pid: number | null;
}

const [state, setState] = createStore<RunState>({
  status: "stopped",
  sessionId: null,
  port: null,
  output: [],
  error: null,
  command: "npm run dev",
  pid: null,
});

function setSessionId(sessionId: string | null): void {
  if (sessionId !== state.sessionId) {
    // Stop any running process
    if (state.status === "running") {
      stop();
    }
    // Generate unique port based on session
    const port = sessionId ? 3000 + (hashCode(sessionId) % 1000) : null;
    setState({
      sessionId,
      port,
      status: "stopped",
      output: [],
      error: null,
      pid: null,
    });
    loadConfig(sessionId);
  }
}

function hashCode(str: string): number {
  let hash = 0;
  for (let i = 0; i < str.length; i++) {
    const char = str.charCodeAt(i);
    hash = (hash << 5) - hash + char;
    hash = hash & hash;
  }
  return Math.abs(hash);
}

function loadConfig(sessionId: string | null): void {
  if (!sessionId) return;
  const key = `cortex-run-${sessionId}`;
  const stored = localStorage.getItem(key);
  if (stored) {
    try {
      const config = JSON.parse(stored);
      setState("command", config.command || "npm run dev");
    } catch {
      // Ignore
    }
  }
}

function saveConfig(): void {
  if (!state.sessionId) return;
  const key = `cortex-run-${state.sessionId}`;
  localStorage.setItem(key, JSON.stringify({ command: state.command }));
}

function setCommand(command: string): void {
  setState("command", command);
  saveConfig();
}

async function start(): Promise<void> {
  if (!state.sessionId || state.status === "running") return;

  setState({ status: "starting", output: [], error: null });

  try {
    const result = await invoke<number>("execute_command_streaming", {
      sessionId: state.sessionId,
      command: "sh",
      args: ["-c", `PORT=${state.port} ${state.command}`],
    });

    setState({ status: "running", pid: result });
  } catch (e) {
    setState({ status: "error", error: String(e) });
  }
}

async function stop(): Promise<void> {
  if (state.pid) {
    try {
      await invoke("execute_command", {
        sessionId: state.sessionId,
        command: "kill",
        args: ["-9", String(state.pid)],
      });
    } catch {
      // Process might already be dead
    }
  }
  setState({ status: "stopped", pid: null });
}

function appendOutput(line: string): void {
  setState("output", (o) => [...o.slice(-500), line]); // Keep last 500 lines
}

function clearOutput(): void {
  setState("output", []);
}

export const runStore = {
  get status() {
    return state.status;
  },
  get sessionId() {
    return state.sessionId;
  },
  get port() {
    return state.port;
  },
  get output() {
    return state.output;
  },
  get error() {
    return state.error;
  },
  get command() {
    return state.command;
  },
  get pid() {
    return state.pid;
  },
  get isRunning() {
    return state.status === "running";
  },
  get url() {
    return state.port ? `http://localhost:${state.port}` : null;
  },

  setSessionId,
  setCommand,
  start,
  stop,
  appendOutput,
  clearOutput,
};
