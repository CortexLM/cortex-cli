import { Component, createResource, For, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";

interface GitHubIssue {
  number: number;
  title: string;
  body: string | null;
  state: string;
  html_url: string;
  author: string;
  labels: string[];
  created_at: string;
  updated_at: string;
}

interface IssueListProps {
  owner: string;
  repo: string;
  onSelect?: (issue: GitHubIssue) => void;
}

export const IssueList: Component<IssueListProps> = (props) => {
  const [issues] = createResource(
    () => ({ owner: props.owner, repo: props.repo }),
    async ({ owner, repo }) => {
      if (!owner || !repo) return [];
      try {
        return await invoke<GitHubIssue[]>("list_github_issues", { owner, repo, state: "open" });
      } catch (err) {
        console.error("[IssueList] Failed to load issues:", err);
        return [];
      }
    }
  );

  const formatDate = (dateStr: string) => {
    const date = new Date(dateStr);
    return date.toLocaleDateString();
  };

  const getLabelColor = (label: string): string => {
    const colors: Record<string, string> = {
      bug: "bg-red-500/20 text-red-400",
      feature: "bg-green-500/20 text-green-400",
      enhancement: "bg-blue-500/20 text-blue-400",
      documentation: "bg-purple-500/20 text-purple-400",
    };
    return colors[label.toLowerCase()] || "bg-gray-500/20 text-gray-400";
  };

  return (
    <div class="issue-list">
      <Show when={issues.loading}>
        <div class="p-4 text-center text-sm text-[var(--text-secondary)]">Loading issues...</div>
      </Show>

      <Show when={!issues.loading && issues()?.length === 0}>
        <div class="p-4 text-center text-sm text-[var(--text-secondary)]">No open issues</div>
      </Show>

      <Show when={!issues.loading && (issues()?.length ?? 0) > 0}>
        <div class="space-y-2">
          <For each={issues()}>
            {(issue) => (
              <button
                class="w-full p-3 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] hover:border-[var(--border-hover)] transition-colors text-left"
                onClick={() => props.onSelect?.(issue)}
              >
                <div class="flex items-start gap-2">
                  <svg
                    class="w-4 h-4 mt-0.5 text-green-400 flex-shrink-0"
                    fill="currentColor"
                    viewBox="0 0 16 16"
                  >
                    <path d="M8 9.5a1.5 1.5 0 100-3 1.5 1.5 0 000 3z" />
                    <path d="M8 0a8 8 0 100 16A8 8 0 008 0zM1.5 8a6.5 6.5 0 1113 0 6.5 6.5 0 01-13 0z" />
                  </svg>
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2 flex-wrap">
                      <span class="text-sm font-medium text-[var(--text-primary)]">
                        #{issue.number}
                      </span>
                      <span class="text-sm text-[var(--text-primary)]">{issue.title}</span>
                    </div>
                    <Show when={issue.labels.length > 0}>
                      <div class="flex flex-wrap gap-1 mt-1">
                        <For each={issue.labels.slice(0, 3)}>
                          {(label) => (
                            <span class={`px-1.5 py-0.5 text-xs rounded ${getLabelColor(label)}`}>
                              {label}
                            </span>
                          )}
                        </For>
                      </div>
                    </Show>
                    <div class="flex items-center gap-2 mt-1 text-xs text-[var(--text-secondary)]">
                      <span>by {issue.author}</span>
                      <span>•</span>
                      <span>{formatDate(issue.created_at)}</span>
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
