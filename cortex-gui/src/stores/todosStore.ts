import { createStore } from "solid-js/store";

export interface Todo {
  id: string;
  text: string;
  completed: boolean;
  createdAt: number;
  sessionId: string;
}

interface TodosState {
  todos: Todo[];
  sessionId: string | null;
}

const [state, setState] = createStore<TodosState>({
  todos: [],
  sessionId: null,
});

function setSessionId(sessionId: string | null): void {
  if (sessionId !== state.sessionId) {
    setState({ sessionId, todos: [] });
    if (sessionId) {
      loadTodos(sessionId);
    }
  }
}

function loadTodos(sessionId: string): void {
  // Load from localStorage for persistence
  const key = `cortex-todos-${sessionId}`;
  const stored = localStorage.getItem(key);
  if (stored) {
    try {
      const todos = JSON.parse(stored) as Todo[];
      setState("todos", todos);
    } catch {
      setState("todos", []);
    }
  }
}

function saveTodos(): void {
  if (!state.sessionId) return;
  const key = `cortex-todos-${state.sessionId}`;
  localStorage.setItem(key, JSON.stringify(state.todos));
}

function addTodo(text: string): void {
  if (!state.sessionId || !text.trim()) return;

  const todo: Todo = {
    id: crypto.randomUUID(),
    text: text.trim(),
    completed: false,
    createdAt: Date.now(),
    sessionId: state.sessionId,
  };

  setState("todos", (todos) => [...todos, todo]);
  saveTodos();
}

function toggleTodo(id: string): void {
  setState(
    "todos",
    (todo) => todo.id === id,
    "completed",
    (c) => !c
  );
  saveTodos();
}

function removeTodo(id: string): void {
  setState("todos", (todos) => todos.filter((t) => t.id !== id));
  saveTodos();
}

function updateTodo(id: string, text: string): void {
  setState("todos", (todo) => todo.id === id, "text", text);
  saveTodos();
}

function clearCompleted(): void {
  setState("todos", (todos) => todos.filter((t) => !t.completed));
  saveTodos();
}

function clearAll(): void {
  setState("todos", []);
  saveTodos();
}

export const todosStore = {
  get todos() {
    return state.todos;
  },
  get sessionId() {
    return state.sessionId;
  },
  get completedCount() {
    return state.todos.filter((t) => t.completed).length;
  },
  get pendingCount() {
    return state.todos.filter((t) => !t.completed).length;
  },
  get allCompleted() {
    return state.todos.length > 0 && state.todos.every((t) => t.completed);
  },
  get hasIncomplete() {
    return state.todos.some((t) => !t.completed);
  },
  get canMerge() {
    return state.todos.length === 0 || state.todos.every((t) => t.completed);
  },

  setSessionId,
  addTodo,
  toggleTodo,
  removeTodo,
  updateTodo,
  clearCompleted,
  clearAll,
};
