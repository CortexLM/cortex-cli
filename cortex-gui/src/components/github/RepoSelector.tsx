import { Component, createResource, For, Show, createSignal } from "solid-js";
import { invoke } from "@tauri-apps/api/core";

interface GitHubRepo {
  id: number;
  name: string;
  full_name: string;
  description: string | null;
  default_branch: string;
  private: boolean;
  html_url: string;
}

interface RepoSelectorProps {
  onSelect: (repo: GitHubRepo) => void;
  selectedRepo?: GitHubRepo | null;
}

export const RepoSelector: Component<RepoSelectorProps> = (props) => {
  const [isOpen, setIsOpen] = createSignal(false);
  const [repos] = createResource(async () => {
    try {
      return await invoke<GitHubRepo[]>("list_github_repos", { limit: 50 });
    } catch (err) {
      console.error("[RepoSelector] Failed to load repos:", err);
      return [];
    }
  });

  const handleSelect = (repo: GitHubRepo) => {
    props.onSelect(repo);
    setIsOpen(false);
  };

  return (
    <div class="repo-selector relative">
      <button
        onClick={() => setIsOpen(!isOpen())}
        class="flex items-center gap-2 px-3 py-2 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] hover:border-[var(--border-hover)] transition-colors w-full"
      >
        <svg class="w-4 h-4 text-[var(--text-secondary)]" fill="currentColor" viewBox="0 0 16 16">
          <path d="M2 2.5A2.5 2.5 0 014.5 0h8.75a.75.75 0 01.75.75v12.5a.75.75 0 01-.75.75h-2.5a.75.75 0 110-1.5h1.75v-2h-8a1 1 0 00-.714 1.7.75.75 0 01-1.072 1.05A2.495 2.495 0 012 11.5v-9zm10.5-1V9h-8c-.356 0-.694.074-1 .208V2.5a1 1 0 011-1h8z" />
        </svg>
        <span class="flex-1 text-left truncate">
          {props.selectedRepo?.full_name || "Select repository..."}
        </span>
        <svg
          class={`w-4 h-4 transition-transform ${isOpen() ? "rotate-180" : ""}`}
          fill="none"
          stroke="currentColor"
          viewBox="0 0 24 24"
        >
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M19 9l-7 7-7-7"
          />
        </svg>
      </button>

      <Show when={isOpen()}>
        <div class="absolute z-50 mt-1 w-full max-h-64 overflow-y-auto rounded-lg bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-xl">
          <Show when={repos.loading}>
            <div class="p-3 text-center text-sm text-[var(--text-secondary)]">
              Loading repositories...
            </div>
          </Show>

          <Show when={!repos.loading && repos()?.length === 0}>
            <div class="p-3 text-center text-sm text-[var(--text-secondary)]">
              No repositories found
            </div>
          </Show>

          <Show when={!repos.loading && (repos()?.length ?? 0) > 0}>
            <For each={repos()}>
              {(repo) => (
                <button
                  class="w-full flex items-start gap-2 px-3 py-2 text-left hover:bg-[var(--bg-hover)] transition-colors"
                  onClick={() => handleSelect(repo)}
                >
                  <svg
                    class="w-4 h-4 mt-0.5 text-[var(--text-secondary)] flex-shrink-0"
                    fill="currentColor"
                    viewBox="0 0 16 16"
                  >
                    <path d="M2 2.5A2.5 2.5 0 014.5 0h8.75a.75.75 0 01.75.75v12.5a.75.75 0 01-.75.75h-2.5a.75.75 0 110-1.5h1.75v-2h-8a1 1 0 00-.714 1.7.75.75 0 01-1.072 1.05A2.495 2.495 0 012 11.5v-9zm10.5-1V9h-8c-.356 0-.694.074-1 .208V2.5a1 1 0 011-1h8z" />
                  </svg>
                  <div class="flex-1 min-w-0">
                    <div class="flex items-center gap-2">
                      <span class="text-sm font-medium text-[var(--text-primary)] truncate">
                        {repo.full_name}
                      </span>
                      <Show when={repo.private}>
                        <span class="px-1.5 py-0.5 text-xs rounded bg-yellow-500/20 text-yellow-400">
                          Private
                        </span>
                      </Show>
                    </div>
                    <Show when={repo.description}>
                      <p class="text-xs text-[var(--text-secondary)] truncate mt-0.5">
                        {repo.description}
                      </p>
                    </Show>
                  </div>
                </button>
              )}
            </For>
          </Show>
        </div>
      </Show>
    </div>
  );
};
