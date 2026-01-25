import { createStore } from "solid-js/store";

interface NotesState {
  content: string;
  sessionId: string | null;
  lastSaved: number | null;
  isDirty: boolean;
}

const [state, setState] = createStore<NotesState>({
  content: "",
  sessionId: null,
  lastSaved: null,
  isDirty: false,
});

function setSessionId(sessionId: string | null): void {
  if (sessionId !== state.sessionId) {
    // Save current notes before switching
    if (state.sessionId && state.isDirty) {
      saveNotes();
    }
    setState({ sessionId, content: "", lastSaved: null, isDirty: false });
    if (sessionId) {
      loadNotes(sessionId);
    }
  }
}

function loadNotes(sessionId: string): void {
  const key = `cortex-notes-${sessionId}`;
  const stored = localStorage.getItem(key);
  if (stored) {
    try {
      const data = JSON.parse(stored);
      setState({ content: data.content || "", lastSaved: data.lastSaved });
    } catch {
      setState({ content: "", lastSaved: null });
    }
  }
}

function saveNotes(): void {
  if (!state.sessionId) return;
  const key = `cortex-notes-${state.sessionId}`;
  const data = { content: state.content, lastSaved: Date.now() };
  localStorage.setItem(key, JSON.stringify(data));
  setState({ lastSaved: data.lastSaved, isDirty: false });
}

function updateContent(content: string): void {
  setState({ content, isDirty: true });
}

function clearNotes(): void {
  setState({ content: "", isDirty: true });
  saveNotes();
}

// Auto-save debounced
let saveTimeout: ReturnType<typeof setTimeout> | null = null;
function updateContentWithAutoSave(content: string): void {
  updateContent(content);
  if (saveTimeout) clearTimeout(saveTimeout);
  saveTimeout = setTimeout(() => saveNotes(), 1000);
}

export const notesStore = {
  get content() {
    return state.content;
  },
  get sessionId() {
    return state.sessionId;
  },
  get lastSaved() {
    return state.lastSaved;
  },
  get isDirty() {
    return state.isDirty;
  },
  get hasNotes() {
    return state.content.trim().length > 0;
  },

  setSessionId,
  updateContent: updateContentWithAutoSave,
  saveNotes,
  clearNotes,
};
