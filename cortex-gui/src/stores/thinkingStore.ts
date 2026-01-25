import { createStore } from "solid-js/store";

export type ThinkingLevel = "off" | "on" | "low" | "medium" | "high" | "xhigh";

interface ThinkingState {
  level: ThinkingLevel;
  sessionId: string | null;
  agentType: "claude" | "codex" | null;
}

const [state, setState] = createStore<ThinkingState>({
  level: "on",
  sessionId: null,
  agentType: null,
});

function setSessionId(sessionId: string | null, agentType?: "claude" | "codex"): void {
  if (sessionId !== state.sessionId) {
    setState({ sessionId, agentType: agentType || null });
    if (sessionId) {
      loadThinkingLevel(sessionId);
    }
  }
}

function loadThinkingLevel(sessionId: string): void {
  const key = `cortex-thinking-${sessionId}`;
  const stored = localStorage.getItem(key);
  if (stored) {
    setState("level", stored as ThinkingLevel);
  } else {
    // Default based on agent type
    setState("level", state.agentType === "codex" ? "medium" : "on");
  }
}

function setLevel(level: ThinkingLevel): void {
  setState("level", level);
  if (state.sessionId) {
    const key = `cortex-thinking-${state.sessionId}`;
    localStorage.setItem(key, level);
  }
}

function toggle(): void {
  if (state.agentType === "codex") {
    // Cycle through codex levels
    const levels: ThinkingLevel[] = ["off", "low", "medium", "high", "xhigh"];
    const idx = levels.indexOf(state.level);
    const nextIdx = (idx + 1) % levels.length;
    setLevel(levels[nextIdx]);
  } else {
    // Claude: simple on/off
    setLevel(state.level === "on" ? "off" : "on");
  }
}

export const thinkingStore = {
  get level() {
    return state.level;
  },
  get sessionId() {
    return state.sessionId;
  },
  get agentType() {
    return state.agentType;
  },
  get isEnabled() {
    return state.level !== "off";
  },
  get label() {
    if (state.level === "off") return "Thinking Off";
    if (state.level === "on") return "Thinking On";
    return `Thinking ${state.level.charAt(0).toUpperCase() + state.level.slice(1)}`;
  },

  setSessionId,
  setLevel,
  toggle,
};
