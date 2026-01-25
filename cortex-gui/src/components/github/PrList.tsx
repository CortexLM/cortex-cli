import { Component, createResource, For, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";

interface GitHubPr {
  number: number;
  title: string;
  body: string | null;
  state: string;
  html_url: string;
  head_branch: string;
  base_branch: string;
  author: string;
  created_at: string;
  updated_at: string;
  draft: boolean;
  mergeable: boolean | null;
}

interface PrListProps {
  owner: string;
  repo: string;
  onSelect?: (pr: GitHubPr) => void;
}

export const PrList: Component<PrListProps> = (props) => {
  const [prs] = createResource(
    () => ({ owner: props.owner, repo: props.repo }),
    async ({ owner, repo }) => {
      if (!owner || !repo) return [];
      try {
        return await invoke<GitHubPr[]>("list_github_prs", { owner, repo, state: "open" });
      } catch (err) {
        console.error("[PrList] Failed to load PRs:", err);
        return [];
      }
    }
  );

  const formatDate = (dateStr: string) => {
    const date = new Date(dateStr);
    return date.toLocaleDateString();
  };

  return (
    <div class="pr-list">
      <Show when={prs.loading}>
        <div class="p-4 text-center text-sm text-[var(--text-secondary)]">
          Loading pull requests...
        </div>
      </Show>

      <Show when={!prs.loading && prs()?.length === 0}>
        <div class="p-4 text-center text-sm text-[var(--text-secondary)]">
          No open pull requests
        </div>
      </Show>

      <Show when={!prs.loading && (prs()?.length ?? 0) > 0}>
        <div class="space-y-2">
          <For each={prs()}>
            {(pr) => (
              <button
                class="w-full p-3 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] hover:border-[var(--border-hover)] transition-colors text-left"
                onClick={() => props.onSelect?.(pr)}
              >
                <div class="flex items-start gap-2">
                  <svg
                    class="w-4 h-4 mt-0.5 text-green-400 flex-shrink-0"
                    fill="currentColor"
                    viewBox="0 0 16 16"
                  >
                    <path d="M1.5 3.25a2.25 2.25 0 113 2.122v5.256a2.251 2.251 0 11-1.5 0V5.372A2.25 2.25 0 011.5 3.25zm5.677-.177L9.573.677A.25.25 0 0110 .854v4.792a.25.25 0 01-.427.177L7.177 3.427a.25.25 0 010-.354zM3.75 2.5a.75.75 0 100 1.5.75.75 0 000-1.5zm0 9.5a.75.75 0 100 1.5.75.75 0 000-1.5zm8.25-.75a.75.75 0 10-1.5 0 .75.75 0 001.5 0zm-.75-8.25a2.25 2.25 0 11-4.5 0 2.25 2.25 0 014.5 0z" />
                  </svg>
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2">
                      <span class="text-sm font-medium text-[var(--text-primary)]">
                        #{pr.number}
                      </span>
                      <span class="text-sm text-[var(--text-primary)] truncate">{pr.title}</span>
                      <Show when={pr.draft}>
                        <span class="px-1.5 py-0.5 text-xs rounded bg-gray-500/20 text-gray-400">
                          Draft
                        </span>
                      </Show>
                    </div>
                    <div class="flex items-center gap-2 mt-1 text-xs text-[var(--text-secondary)]">
                      <span>
                        {pr.head_branch} → {pr.base_branch}
                      </span>
                      <span>•</span>
                      <span>by {pr.author}</span>
                      <span>•</span>
                      <span>{formatDate(pr.created_at)}</span>
                    </div>
                  </div>
                </div>
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
