import { Component, createSignal, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { todosStore } from "../../stores/todosStore";

interface CreatePrDialogProps {
  isOpen: boolean;
  onClose: () => void;
  onCreated?: (pr: { number: number; html_url: string }) => void;
  owner: string;
  repo: string;
  headBranch: string;
  baseBranch?: string;
}

export const CreatePrDialog: Component<CreatePrDialogProps> = (props) => {
  const [title, setTitle] = createSignal("");
  const [body, setBody] = createSignal("");
  const [isDraft, setIsDraft] = createSignal(false);
  const [isCreating, setIsCreating] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [acknowledgedTodos, setAcknowledgedTodos] = createSignal(false);

  const handleCreate = async () => {
    if (!title().trim()) {
      setError("Title is required");
      return;
    }

    setIsCreating(true);
    setError(null);

    try {
      const pr = await invoke<{ number: number; html_url: string }>("create_github_pr", {
        owner: props.owner,
        repo: props.repo,
        title: title(),
        body: body() || null,
        headBranch: props.headBranch,
        baseBranch: props.baseBranch || "main",
        draft: isDraft(),
      });

      props.onCreated?.(pr);
      props.onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to create PR");
    } finally {
      setIsCreating(false);
    }
  };

  return (
    <Show when={props.isOpen}>
      <div
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
        onClick={props.onClose}
      >
        <div
          class="w-full max-w-lg p-6 rounded-xl bg-card border border-border shadow-xl"
          onClick={(e) => e.stopPropagation()}
        >
          <div class="flex items-center justify-between mb-4">
            <h2 class="text-lg font-semibold text-foreground">Create Pull Request</h2>
            <button
              onClick={props.onClose}
              class="p-1 rounded hover:bg-secondary text-muted-foreground transition-colors duration-150"
            >
              <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M6 18L18 6M6 6l12 12"
                />
              </svg>
            </button>
          </div>

          <div class="mb-4 p-3 rounded-lg bg-secondary border border-border text-sm">
            <div class="flex items-center gap-2 text-muted-foreground">
              <span class="font-medium text-foreground">{props.headBranch}</span>
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M14 5l7 7m0 0l-7 7m7-7H3"
                />
              </svg>
              <span class="font-medium text-foreground">{props.baseBranch || "main"}</span>
            </div>
            <div class="text-xs text-muted-foreground mt-1">
              {props.owner}/{props.repo}
            </div>
          </div>

          <Show when={error()}>
            <div class="mb-4 p-3 rounded-lg bg-destructive/10 border border-destructive text-destructive text-sm">
              {error()}
            </div>
          </Show>

          <Show when={todosStore.hasIncomplete}>
            <div class="mb-4 p-3 rounded-lg bg-primary/10 border border-primary text-foreground text-sm">
              <p class="font-medium mb-2">⚠️ Incomplete todos detected</p>
              <p class="text-xs text-muted-foreground mb-3">
                You have {todosStore.pendingCount} incomplete todo
                {todosStore.pendingCount !== 1 ? "s" : ""}. Consider completing them before creating
                the PR.
              </p>
              <label class="flex items-center gap-2 cursor-pointer">
                <input
                  type="checkbox"
                  checked={acknowledgedTodos()}
                  onChange={(e) => setAcknowledgedTodos(e.currentTarget.checked)}
                  class="rounded border-border"
                />
                <span class="text-xs">I understand there are incomplete todos</span>
              </label>
            </div>
          </Show>

          <div class="space-y-4">
            <div>
              <label class="block text-sm font-medium text-muted-foreground mb-1">Title *</label>
              <input
                type="text"
                value={title()}
                onInput={(e) => setTitle(e.currentTarget.value)}
                placeholder="Add a title"
                class="w-full px-3 py-2 rounded-lg bg-background border border-border text-foreground placeholder:text-muted-foreground focus:border-primary focus:outline-none transition-colors duration-150"
              />
            </div>

            <div>
              <label class="block text-sm font-medium text-muted-foreground mb-1">
                Description
              </label>
              <textarea
                value={body()}
                onInput={(e) => setBody(e.currentTarget.value)}
                placeholder="Add a description..."
                rows={6}
                class="w-full px-3 py-2 rounded-lg bg-background border border-border text-foreground placeholder:text-muted-foreground focus:border-primary focus:outline-none resize-none transition-colors duration-150"
              />
            </div>

            <label class="flex items-center gap-2 cursor-pointer">
              <input
                type="checkbox"
                checked={isDraft()}
                onChange={(e) => setIsDraft(e.currentTarget.checked)}
                class="rounded border-border"
              />
              <span class="text-sm text-muted-foreground">Create as draft</span>
            </label>
          </div>

          <div class="flex justify-end gap-2 mt-6">
            <button
              onClick={props.onClose}
              class="px-4 py-2 rounded-lg bg-secondary text-secondary-foreground hover:bg-secondary/80 transition-colors duration-150"
            >
              Cancel
            </button>
            <button
              onClick={handleCreate}
              disabled={
                isCreating() ||
                !title().trim() ||
                (todosStore.hasIncomplete && !acknowledgedTodos())
              }
              class="px-4 py-2 rounded-lg bg-primary text-primary-foreground hover:bg-primary/90 disabled:opacity-50 disabled:cursor-not-allowed transition-colors duration-150"
              title={
                todosStore.hasIncomplete && !acknowledgedTodos()
                  ? "Acknowledge incomplete todos to proceed"
                  : ""
              }
            >
              {isCreating() ? "Creating..." : "Create Pull Request"}
            </button>
          </div>
        </div>
      </div>
    </Show>
  );
};
