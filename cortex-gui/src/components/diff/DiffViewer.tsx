import { Component, For, Show, createEffect } from "solid-js";
import { diffStore, DiffFile } from "../../stores/diffStore";

interface DiffViewerProps {
  sessionId: string;
  files?: DiffFile[];
}

export const DiffViewer: Component<DiffViewerProps> = (props) => {
  createEffect(() => {
    diffStore.setSessionId(props.sessionId);
    if (props.files) {
      diffStore.setFiles(props.files);
    }
  });

  const statusIcon = (status: DiffFile["status"]) => {
    switch (status) {
      case "added":
        return <span class="text-green-400">A</span>;
      case "modified":
        return <span class="text-yellow-400">M</span>;
      case "deleted":
        return <span class="text-red-400">D</span>;
      case "renamed":
        return <span class="text-blue-400">R</span>;
    }
  };

  return (
    <div class="diff-viewer flex h-full">
      {/* File List */}
      <div class="w-64 border-r border-[var(--border-color)] flex flex-col">
        <div class="p-3 border-b border-[var(--border-color)] flex items-center justify-between">
          <span class="text-sm font-medium text-[var(--text-primary)]">
            Files ({diffStore.viewedCount}/{diffStore.totalCount})
          </span>
          <div class="flex gap-1">
            <button
              onClick={() =>
                diffStore.setViewMode(diffStore.viewMode === "inline" ? "side-by-side" : "inline")
              }
              class="p-1 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)]"
              title={diffStore.viewMode === "inline" ? "Side by side" : "Inline"}
            >
              <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M9 17V7m0 10a2 2 0 01-2 2H5a2 2 0 01-2-2V7a2 2 0 012-2h2a2 2 0 012 2m0 10a2 2 0 002 2h2a2 2 0 002-2M9 7a2 2 0 012-2h2a2 2 0 012 2m0 10V7"
                />
              </svg>
            </button>
          </div>
        </div>

        <div class="flex-1 overflow-y-auto">
          <For each={diffStore.files}>
            {(file) => (
              <div
                class={`flex items-center gap-2 px-3 py-2 cursor-pointer hover:bg-[var(--bg-hover)] ${
                  file.path === diffStore.selectedFile ? "bg-[var(--bg-hover)]" : ""
                } ${diffStore.isViewed(file.path) ? "opacity-60" : ""}`}
                onClick={() => diffStore.selectFile(file.path)}
              >
                <button
                  onClick={(e) => {
                    e.stopPropagation();
                    diffStore.toggleViewed(file.path);
                  }}
                  class={`w-4 h-4 rounded border flex items-center justify-center ${
                    diffStore.isViewed(file.path)
                      ? "bg-green-500 border-green-500"
                      : "border-[var(--border-color)]"
                  }`}
                >
                  <Show when={diffStore.isViewed(file.path)}>
                    <svg
                      class="w-3 h-3 text-white"
                      fill="none"
                      stroke="currentColor"
                      viewBox="0 0 24 24"
                    >
                      <path
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        stroke-width="3"
                        d="M5 13l4 4L19 7"
                      />
                    </svg>
                  </Show>
                </button>
                {statusIcon(file.status)}
                <span class="flex-1 text-sm text-[var(--text-primary)] truncate">
                  {file.path.split("/").pop()}
                </span>
                <span class="text-xs text-[var(--text-tertiary)]">
                  <span class="text-green-400">+{file.additions}</span>{" "}
                  <span class="text-red-400">-{file.deletions}</span>
                </span>
              </div>
            )}
          </For>
        </div>

        <div class="p-3 border-t border-[var(--border-color)]">
          <Show when={!diffStore.allViewed}>
            <button
              onClick={() => diffStore.markAllAsViewed()}
              class="w-full py-1.5 text-xs rounded bg-[var(--accent-color)] text-white hover:opacity-90"
            >
              Mark all as viewed
            </button>
          </Show>
          <Show when={diffStore.allViewed}>
            <div class="text-center text-xs text-green-400">All files reviewed ✓</div>
          </Show>
        </div>
      </div>

      {/* Diff Content */}
      <div class="flex-1 overflow-auto">
        <Show
          when={diffStore.selectedFileData}
          fallback={
            <div class="flex items-center justify-center h-full text-[var(--text-tertiary)]">
              Select a file to view diff
            </div>
          }
        >
          {(file) => (
            <div class="p-4">
              <div class="flex items-center justify-between mb-4">
                <h3 class="text-sm font-mono text-[var(--text-primary)]">{file().path}</h3>
                <div class="flex gap-2">
                  <button
                    onClick={() => diffStore.prevFile()}
                    disabled={diffStore.files.indexOf(file()) === 0}
                    class="px-2 py-1 text-xs rounded bg-[var(--bg-secondary)] disabled:opacity-50"
                  >
                    ← Prev
                  </button>
                  <button
                    onClick={() => diffStore.nextFile()}
                    disabled={diffStore.files.indexOf(file()) === diffStore.files.length - 1}
                    class="px-2 py-1 text-xs rounded bg-[var(--bg-secondary)] disabled:opacity-50"
                  >
                    Next →
                  </button>
                </div>
              </div>
              <pre class="text-xs font-mono bg-[var(--bg-secondary)] p-4 rounded overflow-x-auto">
                {file().newContent || "Binary file or content not available"}
              </pre>
            </div>
          )}
        </Show>
      </div>
    </div>
  );
};
