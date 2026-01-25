import { Component, For, Show, createSignal } from "solid-js";
import { todosStore } from "../../stores/todosStore";
import { TodoItem } from "./TodoItem";

interface TodoListProps {
  sessionId: string;
}

export const TodoList: Component<TodoListProps> = (props) => {
  const [newTodoText, setNewTodoText] = createSignal("");

  // Set session when component mounts or sessionId changes
  todosStore.setSessionId(props.sessionId);

  const handleAddTodo = () => {
    const text = newTodoText().trim();
    if (text) {
      todosStore.addTodo(text);
      setNewTodoText("");
    }
  };

  const handleKeyPress = (e: KeyboardEvent) => {
    if (e.key === "Enter") {
      handleAddTodo();
    }
  };

  return (
    <div class="todo-list flex flex-col h-full">
      <div class="flex items-center justify-between p-3 border-b border-[var(--border-color)]">
        <h3 class="text-sm font-medium text-[var(--text-primary)]">Todos</h3>
        <div class="flex items-center gap-2 text-xs text-[var(--text-secondary)]">
          <span>
            {todosStore.completedCount}/{todosStore.todos.length}
          </span>
          <Show when={todosStore.allCompleted && todosStore.todos.length > 0}>
            <span class="text-green-400">✓ Ready to merge</span>
          </Show>
        </div>
      </div>

      <div class="flex-1 overflow-y-auto p-3 space-y-2">
        <Show when={todosStore.todos.length === 0}>
          <div class="text-center text-sm text-[var(--text-tertiary)] py-8">
            No todos yet. Add one below.
          </div>
        </Show>

        <For each={todosStore.todos}>
          {(todo) => (
            <TodoItem
              todo={todo}
              onToggle={() => todosStore.toggleTodo(todo.id)}
              onRemove={() => todosStore.removeTodo(todo.id)}
              onUpdate={(text) => todosStore.updateTodo(todo.id, text)}
            />
          )}
        </For>
      </div>

      <div class="p-3 border-t border-[var(--border-color)]">
        <div class="flex gap-2">
          <input
            type="text"
            value={newTodoText()}
            onInput={(e) => setNewTodoText(e.currentTarget.value)}
            onKeyPress={handleKeyPress}
            placeholder="Add a todo..."
            class="flex-1 px-3 py-2 text-sm rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] focus:border-[var(--accent-color)] focus:outline-none"
          />
          <button
            onClick={handleAddTodo}
            disabled={!newTodoText().trim()}
            class="px-3 py-2 rounded-lg bg-[var(--accent-color)] text-white text-sm hover:opacity-90 disabled:opacity-50 disabled:cursor-not-allowed transition-opacity"
          >
            Add
          </button>
        </div>

        <Show when={todosStore.completedCount > 0}>
          <button
            onClick={() => todosStore.clearCompleted()}
            class="mt-2 text-xs text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
          >
            Clear {todosStore.completedCount} completed
          </button>
        </Show>
      </div>
    </div>
  );
};
