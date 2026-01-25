import { createStore } from "solid-js/store";

export interface DiffFile {
  path: string;
  status: "added" | "modified" | "deleted" | "renamed";
  additions: number;
  deletions: number;
  oldContent?: string;
  newContent?: string;
}

interface DiffState {
  files: DiffFile[];
  viewedFiles: Set<string>;
  selectedFile: string | null;
  viewMode: "side-by-side" | "inline";
  sessionId: string | null;
}

const [state, setState] = createStore<DiffState>({
  files: [],
  viewedFiles: new Set(),
  selectedFile: null,
  viewMode: "inline",
  sessionId: null,
});

function setSessionId(sessionId: string | null): void {
  if (sessionId !== state.sessionId) {
    setState({
      sessionId,
      files: [],
      viewedFiles: new Set(),
      selectedFile: null,
    });
    if (sessionId) {
      loadViewedState(sessionId);
    }
  }
}

function loadViewedState(sessionId: string): void {
  const key = `cortex-diff-viewed-${sessionId}`;
  const stored = localStorage.getItem(key);
  if (stored) {
    try {
      const paths = JSON.parse(stored) as string[];
      setState("viewedFiles", new Set(paths));
    } catch {
      // Ignore parse errors
    }
  }
}

function saveViewedState(): void {
  if (!state.sessionId) return;
  const key = `cortex-diff-viewed-${state.sessionId}`;
  localStorage.setItem(key, JSON.stringify([...state.viewedFiles]));
}

function setFiles(files: DiffFile[]): void {
  setState("files", files);
  if (files.length > 0 && !state.selectedFile) {
    setState("selectedFile", files[0].path);
  }
}

function selectFile(path: string): void {
  setState("selectedFile", path);
}

function markAsViewed(path: string): void {
  const newViewed = new Set(state.viewedFiles);
  newViewed.add(path);
  setState("viewedFiles", newViewed);
  saveViewedState();
}

function markAsUnviewed(path: string): void {
  const newViewed = new Set(state.viewedFiles);
  newViewed.delete(path);
  setState("viewedFiles", newViewed);
  saveViewedState();
}

function toggleViewed(path: string): void {
  if (state.viewedFiles.has(path)) {
    markAsUnviewed(path);
  } else {
    markAsViewed(path);
  }
}

function markAllAsViewed(): void {
  const newViewed = new Set(state.files.map((f) => f.path));
  setState("viewedFiles", newViewed);
  saveViewedState();
}

function setViewMode(mode: "side-by-side" | "inline"): void {
  setState("viewMode", mode);
}

function nextFile(): void {
  const idx = state.files.findIndex((f) => f.path === state.selectedFile);
  if (idx < state.files.length - 1) {
    setState("selectedFile", state.files[idx + 1].path);
  }
}

function prevFile(): void {
  const idx = state.files.findIndex((f) => f.path === state.selectedFile);
  if (idx > 0) {
    setState("selectedFile", state.files[idx - 1].path);
  }
}

function nextUnviewedFile(): void {
  const unviewed = state.files.filter((f) => !state.viewedFiles.has(f.path));
  if (unviewed.length > 0) {
    setState("selectedFile", unviewed[0].path);
  }
}

export const diffStore = {
  get files() {
    return state.files;
  },
  get viewedFiles() {
    return state.viewedFiles;
  },
  get selectedFile() {
    return state.selectedFile;
  },
  get viewMode() {
    return state.viewMode;
  },
  get selectedFileData() {
    return state.files.find((f) => f.path === state.selectedFile);
  },
  get viewedCount() {
    return state.viewedFiles.size;
  },
  get totalCount() {
    return state.files.length;
  },
  get allViewed() {
    return state.files.length > 0 && state.files.every((f) => state.viewedFiles.has(f.path));
  },
  isViewed: (path: string) => state.viewedFiles.has(path),

  setSessionId,
  setFiles,
  selectFile,
  markAsViewed,
  markAsUnviewed,
  toggleViewed,
  markAllAsViewed,
  setViewMode,
  nextFile,
  prevFile,
  nextUnviewedFile,
};
