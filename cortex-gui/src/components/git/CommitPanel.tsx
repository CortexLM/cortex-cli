/**
 * CommitPanel component
 *
 * Panel for staging files and creating manual commits.
 * Displays staged and unstaged changes with interactive actions.
 */

import type { Component } from "solid-js";
import { For, Show, createSignal, createMemo } from "solid-js";
import type { GitStatus } from "../../lib/bindings";

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[CommitPanel]";

/**
 * Minimum commit message length for validation
 */
const MIN_COMMIT_MESSAGE_LENGTH = 1;

/**
 * Props for the CommitPanel component
 */
interface CommitPanelProps {
  /** Current git status */
  status: GitStatus;
  /** Callback when commit is requested */
  onCommit: (message: string, files: string[]) => Promise<void>;
  /** Callback when files should be staged */
  onStage: (files: string[]) => void;
  /** Callback when files should be unstaged */
  onUnstage: (files: string[]) => void;
}

/**
 * CommitPanel renders the staging area and commit interface
 */
export const CommitPanel: Component<CommitPanelProps> = (props) => {
  const [message, setMessage] = createSignal("");
  const [isCommitting, setIsCommitting] = createSignal(false);
  const [commitError, setCommitError] = createSignal<string | null>(null);

  /**
   * Check if commit is allowed based on message and staged files
   */
  const canCommit = createMemo(() => {
    const trimmedMessage = message().trim();
    return (
      trimmedMessage.length >= MIN_COMMIT_MESSAGE_LENGTH &&
      props.status.staged.length > 0 &&
      !isCommitting()
    );
  });

  /**
   * Handle commit button click
   */
  const handleCommit = async (): Promise<void> => {
    const trimmedMessage = message().trim();
    if (!canCommit()) {
      return;
    }

    setCommitError(null);
    setIsCommitting(true);

    console.info(LOG_PREFIX, "Starting commit", {
      message: trimmedMessage,
      stagedFilesCount: props.status.staged.length,
    });

    try {
      await props.onCommit(trimmedMessage, props.status.staged);
      console.info(LOG_PREFIX, "Commit completed successfully", {
        filesCommitted: props.status.staged.length,
      });
      setMessage("");
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      console.error(LOG_PREFIX, "Commit failed", {
        error: errorMessage,
      });
      setCommitError(errorMessage);
    } finally {
      setIsCommitting(false);
    }
  };

  /**
   * Handle staging a single file
   */
  const handleStageFile = (file: string): void => {
    console.info(LOG_PREFIX, "Staging file", { file });
    props.onStage([file]);
  };

  /**
   * Handle unstaging a single file
   */
  const handleUnstageFile = (file: string): void => {
    console.info(LOG_PREFIX, "Unstaging file", { file });
    props.onUnstage([file]);
  };

  /**
   * Handle staging all modified files
   */
  const handleStageAll = (): void => {
    const filesToStage = props.status.modified;
    if (filesToStage.length === 0) {
      return;
    }

    console.info(LOG_PREFIX, "Staging all modified files", {
      count: filesToStage.length,
    });
    props.onStage(filesToStage);
  };

  /**
   * Handle commit message input
   */
  const handleMessageInput = (event: InputEvent): void => {
    const target = event.currentTarget as HTMLTextAreaElement;
    setMessage(target.value);
    setCommitError(null);
  };

  /**
   * Handle keyboard shortcuts in textarea
   */
  const handleKeyDown = (event: KeyboardEvent): void => {
    // Cmd/Ctrl + Enter to commit
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter" && canCommit()) {
      event.preventDefault();
      handleCommit();
    }
  };

  return (
    <div class="flex flex-col h-full">
      {/* Staged changes section */}
      <div class="border-b border-border">
        <div class="flex items-center justify-between p-3">
          <h3 class="text-sm font-medium">Staged ({props.status.staged.length})</h3>
        </div>
        <div class="max-h-32 overflow-auto">
          <Show
            when={props.status.staged.length > 0}
            fallback={
              <div class="px-3 py-2 text-xs text-muted-foreground">No files staged for commit</div>
            }
          >
            <For each={props.status.staged}>
              {(file) => (
                <div class="flex items-center justify-between px-3 py-1.5 text-sm hover:bg-accent">
                  <span class="truncate text-green-500" title={file}>
                    {file}
                  </span>
                  <button
                    type="button"
                    onClick={() => handleUnstageFile(file)}
                    class="flex-shrink-0 text-xs text-muted-foreground hover:text-foreground focus:outline-none focus:text-foreground"
                  >
                    unstage
                  </button>
                </div>
              )}
            </For>
          </Show>
        </div>
      </div>

      {/* Unstaged changes section */}
      <div class="border-b border-border">
        <div class="flex items-center justify-between p-3">
          <h3 class="text-sm font-medium">Changes ({props.status.modified.length})</h3>
          <Show when={props.status.modified.length > 0}>
            <button
              type="button"
              onClick={handleStageAll}
              class="text-xs text-primary hover:underline focus:outline-none focus:underline"
            >
              Stage all
            </button>
          </Show>
        </div>
        <div class="max-h-32 overflow-auto">
          <Show
            when={props.status.modified.length > 0}
            fallback={<div class="px-3 py-2 text-xs text-muted-foreground">No modified files</div>}
          >
            <For each={props.status.modified}>
              {(file) => (
                <div class="flex items-center justify-between px-3 py-1.5 text-sm hover:bg-accent">
                  <span class="truncate text-yellow-500" title={file}>
                    {file}
                  </span>
                  <button
                    type="button"
                    onClick={() => handleStageFile(file)}
                    class="flex-shrink-0 text-xs text-muted-foreground hover:text-foreground focus:outline-none focus:text-foreground"
                  >
                    stage
                  </button>
                </div>
              )}
            </For>
          </Show>
        </div>
      </div>

      {/* Untracked files section */}
      <Show when={props.status.untracked.length > 0}>
        <div class="border-b border-border">
          <div class="flex items-center justify-between p-3">
            <h3 class="text-sm font-medium">Untracked ({props.status.untracked.length})</h3>
          </div>
          <div class="max-h-24 overflow-auto">
            <For each={props.status.untracked}>
              {(file) => (
                <div class="flex items-center justify-between px-3 py-1.5 text-sm hover:bg-accent">
                  <span class="truncate text-muted-foreground" title={file}>
                    {file}
                  </span>
                  <button
                    type="button"
                    onClick={() => handleStageFile(file)}
                    class="flex-shrink-0 text-xs text-muted-foreground hover:text-foreground focus:outline-none focus:text-foreground"
                  >
                    stage
                  </button>
                </div>
              )}
            </For>
          </div>
        </div>
      </Show>

      {/* Commit message and button */}
      <div class="flex-1 p-3">
        <textarea
          value={message()}
          onInput={handleMessageInput}
          onKeyDown={handleKeyDown}
          placeholder="Commit message..."
          disabled={isCommitting()}
          class="w-full h-20 resize-none rounded border border-border bg-background p-2 text-sm placeholder:text-muted-foreground focus:outline-none focus:ring-2 focus:ring-primary focus:border-transparent disabled:opacity-50"
        />

        {/* Error message */}
        <Show when={commitError()}>
          <div class="mt-2 text-xs text-red-500">{commitError()}</div>
        </Show>

        {/* Keyboard shortcut hint */}
        <div class="mt-1 text-xs text-muted-foreground">
          <kbd class="rounded bg-muted px-1">Cmd/Ctrl+Enter</kbd> to commit
        </div>

        <button
          type="button"
          onClick={handleCommit}
          disabled={!canCommit()}
          class="mt-2 w-full rounded bg-primary py-2 text-sm text-primary-foreground disabled:opacity-50 focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-1 focus:ring-offset-background"
        >
          {isCommitting()
            ? "Committing..."
            : `Commit (${props.status.staged.length} ${props.status.staged.length === 1 ? "file" : "files"})`}
        </button>
      </div>
    </div>
  );
};
