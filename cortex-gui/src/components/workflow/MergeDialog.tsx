import { Component, createSignal, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { todosStore } from "../../stores/todosStore";

interface MergeDialogProps {
  isOpen: boolean;
  onClose: () => void;
  onMerged?: () => void;
  owner: string;
  repo: string;
  prNumber: number;
  prTitle: string;
}

export const MergeDialog: Component<MergeDialogProps> = (props) => {
  const [mergeMethod, setMergeMethod] = createSignal<"merge" | "squash" | "rebase">("merge");
  const [commitTitle, setCommitTitle] = createSignal("");
  const [commitMessage] = createSignal("");
  const [isMerging, setIsMerging] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const handleMerge = async () => {
    setIsMerging(true);
    setError(null);

    try {
      await invoke<boolean>("merge_github_pr", {
        owner: props.owner,
        repo: props.repo,
        prNumber: props.prNumber,
        commitTitle: commitTitle() || null,
        commitMessage: commitMessage() || null,
        mergeMethod: mergeMethod(),
      });

      props.onMerged?.();
      props.onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to merge PR");
    } finally {
      setIsMerging(false);
    }
  };

  return (
    <Show when={props.isOpen}>
      <div
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
        onClick={props.onClose}
      >
        <div
          class="w-full max-w-md p-6 rounded-xl bg-card border border-border shadow-xl"
          onClick={(e) => e.stopPropagation()}
        >
          <h2 class="text-lg font-semibold text-foreground mb-4">
            Merge Pull Request #{props.prNumber}
          </h2>

          <p class="text-sm text-muted-foreground mb-4">{props.prTitle}</p>

          <Show when={error()}>
            <div class="mb-4 p-3 rounded-lg bg-destructive/10 border border-destructive text-destructive text-sm">
              {error()}
            </div>
          </Show>

          <Show when={!todosStore.canMerge}>
            <div class="mb-4 p-3 rounded-lg bg-primary/10 border border-primary text-foreground text-sm">
              <p class="font-medium mb-1">Incomplete todos</p>
              <p class="text-xs text-muted-foreground">
                You have {todosStore.pendingCount} incomplete todo
                {todosStore.pendingCount !== 1 ? "s" : ""}. Complete them before merging.
              </p>
            </div>
          </Show>

          <div class="space-y-4">
            <div>
              <label class="block text-sm font-medium text-muted-foreground mb-2">
                Merge method
              </label>
              <div class="space-y-2">
                <label class="flex items-center gap-2 cursor-pointer">
                  <input
                    type="radio"
                    name="mergeMethod"
                    checked={mergeMethod() === "merge"}
                    onChange={() => setMergeMethod("merge")}
                  />
                  <span class="text-sm text-foreground">Create a merge commit</span>
                </label>
                <label class="flex items-center gap-2 cursor-pointer">
                  <input
                    type="radio"
                    name="mergeMethod"
                    checked={mergeMethod() === "squash"}
                    onChange={() => setMergeMethod("squash")}
                  />
                  <span class="text-sm text-foreground">Squash and merge</span>
                </label>
                <label class="flex items-center gap-2 cursor-pointer">
                  <input
                    type="radio"
                    name="mergeMethod"
                    checked={mergeMethod() === "rebase"}
                    onChange={() => setMergeMethod("rebase")}
                  />
                  <span class="text-sm text-foreground">Rebase and merge</span>
                </label>
              </div>
            </div>

            <Show when={mergeMethod() !== "rebase"}>
              <div>
                <label class="block text-sm font-medium text-muted-foreground mb-1">
                  Commit title (optional)
                </label>
                <input
                  type="text"
                  value={commitTitle()}
                  onInput={(e) => setCommitTitle(e.currentTarget.value)}
                  placeholder={`Merge pull request #${props.prNumber}`}
                  class="w-full px-3 py-2 rounded-lg bg-background border border-border text-foreground text-sm focus:border-primary transition-colors duration-150"
                />
              </div>
            </Show>
          </div>

          <div class="flex justify-end gap-2 mt-6">
            <button
              onClick={props.onClose}
              class="px-4 py-2 rounded-lg bg-secondary text-secondary-foreground hover:bg-secondary/80 transition-colors duration-150"
            >
              Cancel
            </button>
            <button
              onClick={handleMerge}
              disabled={isMerging() || !todosStore.canMerge}
              class="px-4 py-2 rounded-lg bg-primary text-primary-foreground hover:bg-primary/90 disabled:opacity-50 disabled:cursor-not-allowed transition-colors duration-150"
              title={
                !todosStore.canMerge
                  ? `Complete ${todosStore.pendingCount} todo(s) before merging`
                  : ""
              }
            >
              {isMerging() ? "Merging..." : "Confirm merge"}
            </button>
          </div>
        </div>
      </div>
    </Show>
  );
};
