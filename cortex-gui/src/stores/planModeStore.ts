/**
 * Plan Mode Store
 *
 * Manages the state for plan mode operations including planning phases,
 * question-answer flows, and plan execution.
 */

import { createStore } from "solid-js/store";
import { invoke } from "@tauri-apps/api/core";

// ============================================================
// Types matching the Rust backend
// ============================================================

export type PlanModeState = "inactive" | "planning" | "awaiting_answer" | "plan_ready";

export interface PlanQuestion {
  id: string;
  question: string;
  suggestions: string[];
  required: boolean;
}

export interface PlanState {
  state: PlanModeState;
  summary: string | null;
  questions: PlanQuestion[];
  answered_count: number;
}

// ============================================================
// Store State Interface
// ============================================================

interface PlanModeStoreState {
  sessionId: string | null;
  enabled: boolean;
  state: PlanModeState;
  summary: string | null;
  questions: PlanQuestion[];
  answeredCount: number;
  isLoading: boolean;
  isExecuting: boolean;
  error: string | null;
}

// ============================================================
// Store Instance
// ============================================================

const [state, setState] = createStore<PlanModeStoreState>({
  sessionId: null,
  enabled: false,
  state: "inactive",
  summary: null,
  questions: [],
  answeredCount: 0,
  isLoading: false,
  isExecuting: false,
  error: null,
});

// ============================================================
// Actions
// ============================================================

/**
 * Toggle plan mode on or off for a session.
 *
 * @param sessionId - The session identifier
 * @param enabled - Whether to enable or disable plan mode
 * @throws Error if the backend operation fails
 */
async function togglePlanMode(sessionId: string, enabled: boolean): Promise<void> {
  setState("isLoading", true);
  setState("error", null);

  try {
    const newState = await invoke<PlanModeState>("toggle_plan_mode", {
      sessionId,
      enabled,
    });

    setState({
      sessionId,
      enabled,
      state: newState,
    });
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to toggle plan mode";
    setState("error", errorMessage);
    throw err;
  } finally {
    setState("isLoading", false);
  }
}

/**
 * Load the current plan state from the backend.
 *
 * @param sessionId - The session identifier
 */
async function loadPlanState(sessionId: string): Promise<void> {
  setState("isLoading", true);
  setState("error", null);

  try {
    const planState = await invoke<PlanState>("get_plan_state", { sessionId });

    setState({
      sessionId,
      enabled: planState.state !== "inactive",
      state: planState.state,
      summary: planState.summary,
      questions: planState.questions,
      answeredCount: planState.answered_count,
    });
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to load plan state";
    setState("error", errorMessage);
  } finally {
    setState("isLoading", false);
  }
}

/**
 * Answer a plan question.
 *
 * @param questionId - The question identifier
 * @param answer - The answer to submit
 */
async function answerQuestion(questionId: string, answer: string): Promise<void> {
  const sessionId = state.sessionId;
  if (!sessionId) {
    setState("error", "No active session");
    return;
  }

  setState("isLoading", true);
  setState("error", null);

  try {
    await invoke<void>("answer_plan_question", {
      sessionId,
      questionId,
      answer,
    });

    // Remove the answered question from local state
    setState("questions", (q) => q.filter((question) => question.id !== questionId));
    setState("answeredCount", (c) => c + 1);

    // If no more questions, plan might be ready
    if (state.questions.length === 0) {
      setState("state", "plan_ready");
    }
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to answer question";
    setState("error", errorMessage);
  } finally {
    setState("isLoading", false);
  }
}

/**
 * Execute the current plan.
 */
async function executePlan(): Promise<void> {
  const sessionId = state.sessionId;
  if (!sessionId) {
    setState("error", "No active session");
    return;
  }

  setState("isExecuting", true);
  setState("error", null);

  try {
    await invoke<void>("execute_plan", { sessionId });

    // Reset plan mode after execution
    setState({
      enabled: false,
      state: "inactive",
      summary: null,
      questions: [],
      answeredCount: 0,
    });
  } catch (err) {
    const errorMessage = err instanceof Error ? err.message : "Failed to execute plan";
    setState("error", errorMessage);
  } finally {
    setState("isExecuting", false);
  }
}

/**
 * Cancel the current plan and reset state.
 */
function cancelPlan(): void {
  setState({
    enabled: false,
    state: "inactive",
    summary: null,
    questions: [],
    answeredCount: 0,
    error: null,
  });
}

/**
 * Add a question to the plan.
 *
 * @param question - The question to add
 */
function addQuestion(question: PlanQuestion): void {
  setState("questions", (questions) => [...questions, question]);
  setState("state", "awaiting_answer");
}

/**
 * Update the plan summary.
 *
 * @param summary - The new summary text
 */
function updateSummary(summary: string): void {
  setState("summary", summary);
}

/**
 * Set the active session ID and reset state if session changes.
 *
 * @param sessionId - The session identifier or null to clear
 */
function setSessionId(sessionId: string | null): void {
  if (sessionId !== state.sessionId) {
    // Reset state when session changes
    setState({
      sessionId,
      enabled: false,
      state: "inactive",
      summary: null,
      questions: [],
      answeredCount: 0,
      error: null,
    });
  }
}

/**
 * Clear the current error state.
 */
function clearError(): void {
  setState("error", null);
}

// ============================================================
// Export Store
// ============================================================

export const planModeStore = {
  // State getters
  get sessionId() {
    return state.sessionId;
  },
  get enabled() {
    return state.enabled;
  },
  get state() {
    return state.state;
  },
  get summary() {
    return state.summary;
  },
  get questions() {
    return state.questions;
  },
  get answeredCount() {
    return state.answeredCount;
  },
  get isLoading() {
    return state.isLoading;
  },
  get isExecuting() {
    return state.isExecuting;
  },
  get error() {
    return state.error;
  },
  get hasQuestions() {
    return state.questions.length > 0;
  },
  get isReady() {
    return state.state === "plan_ready";
  },

  // Actions
  togglePlanMode,
  loadPlanState,
  answerQuestion,
  executePlan,
  cancelPlan,
  addQuestion,
  updateSummary,
  setSessionId,
  clearError,
};
