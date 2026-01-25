import { Component, createSignal, Show } from "solid-js";
import type { Todo } from "../../stores/todosStore";

interface TodoItemProps {
  todo: Todo;
  onToggle: () => void;
  onRemove: () => void;
  onUpdate: (text: string) => void;
}

export const TodoItem: Component<TodoItemProps> = (props) => {
  const [isEditing, setIsEditing] = createSignal(false);
  const [editText, setEditText] = createSignal(props.todo.text);

  const handleSave = () => {
    const text = editText().trim();
    if (text && text !== props.todo.text) {
      props.onUpdate(text);
    }
    setIsEditing(false);
  };

  const handleCancel = () => {
    setEditText(props.todo.text);
    setIsEditing(false);
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Enter") {
      handleSave();
    } else if (e.key === "Escape") {
      handleCancel();
    }
  };

  return (
    <div
      class={`todo-item flex items-center gap-2 p-2 rounded-lg hover:bg-[var(--bg-hover)] group ${
        props.todo.completed ? "opacity-60" : ""
      }`}
    >
      <button
        onClick={props.onToggle}
        class={`w-5 h-5 rounded border-2 flex items-center justify-center transition-colors ${
          props.todo.completed
            ? "bg-green-500 border-green-500"
            : "border-[var(--border-color)] hover:border-[var(--accent-color)]"
        }`}
      >
        <Show when={props.todo.completed}>
          <svg class="w-3 h-3 text-white" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="3"
              d="M5 13l4 4L19 7"
            />
          </svg>
        </Show>
      </button>

      <Show
        when={!isEditing()}
        fallback={
          <input
            type="text"
            value={editText()}
            onInput={(e) => setEditText(e.currentTarget.value)}
            onBlur={handleSave}
            onKeyDown={handleKeyDown}
            class="flex-1 px-2 py-1 text-sm rounded bg-[var(--bg-secondary)] border border-[var(--accent-color)] text-[var(--text-primary)] focus:outline-none"
            autofocus
          />
        }
      >
        <span
          class={`flex-1 text-sm text-[var(--text-primary)] ${
            props.todo.completed ? "line-through" : ""
          }`}
          onDblClick={() => setIsEditing(true)}
        >
          {props.todo.text}
        </span>
      </Show>

      <button
        onClick={props.onRemove}
        class="opacity-0 group-hover:opacity-100 p-1 rounded hover:bg-red-500/20 text-[var(--text-secondary)] hover:text-red-400 transition-all"
      >
        <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M6 18L18 6M6 6l12 12"
          />
        </svg>
      </button>
    </div>
  );
};
