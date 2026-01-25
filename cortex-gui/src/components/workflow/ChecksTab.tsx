import { Component, createResource, For, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";

interface GitHubCheck {
  name: string;
  status: string;
  conclusion: string | null;
  html_url: string | null;
}

interface ChecksTabProps {
  owner: string;
  repo: string;
  prNumber: number;
}

export const ChecksTab: Component<ChecksTabProps> = (props) => {
  const [checks] = createResource(
    () => ({ owner: props.owner, repo: props.repo, pr: props.prNumber }),
    async ({ owner, repo, pr }) => {
      if (!owner || !repo || !pr) return [];
      try {
        return await invoke<GitHubCheck[]>("get_pr_checks", { owner, repo, prNumber: pr });
      } catch (err) {
        console.error("[ChecksTab] Failed to load checks:", err);
        return [];
      }
    }
  );

  const getStatusIcon = (status: string, conclusion: string | null) => {
    if (status === "completed") {
      switch (conclusion) {
        case "success":
          return (
            <svg class="w-4 h-4 text-green-400" fill="currentColor" viewBox="0 0 16 16">
              <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z" />
            </svg>
          );
        case "failure":
          return (
            <svg class="w-4 h-4 text-red-400" fill="currentColor" viewBox="0 0 16 16">
              <path d="M3.72 3.72a.75.75 0 011.06 0L8 6.94l3.22-3.22a.75.75 0 111.06 1.06L9.06 8l3.22 3.22a.75.75 0 11-1.06 1.06L8 9.06l-3.22 3.22a.75.75 0 01-1.06-1.06L6.94 8 3.72 4.78a.75.75 0 010-1.06z" />
            </svg>
          );
        case "skipped":
          return (
            <svg class="w-4 h-4 text-gray-400" fill="currentColor" viewBox="0 0 16 16">
              <path d="M8 4a4 4 0 100 8 4 4 0 000-8zM2 8a6 6 0 1112 0A6 6 0 012 8z" />
            </svg>
          );
        default:
          return (
            <svg class="w-4 h-4 text-yellow-400" fill="currentColor" viewBox="0 0 16 16">
              <path d="M8 4a4 4 0 100 8 4 4 0 000-8z" />
            </svg>
          );
      }
    }
    if (status === "in_progress") {
      return (
        <svg class="w-4 h-4 text-yellow-400 animate-spin" fill="none" viewBox="0 0 24 24">
          <circle
            class="opacity-25"
            cx="12"
            cy="12"
            r="10"
            stroke="currentColor"
            stroke-width="4"
          />
          <path
            class="opacity-75"
            fill="currentColor"
            d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
          />
        </svg>
      );
    }
    return (
      <svg class="w-4 h-4 text-gray-400" fill="currentColor" viewBox="0 0 16 16">
        <path d="M8 4a4 4 0 100 8 4 4 0 000-8z" />
      </svg>
    );
  };

  const getSummary = () => {
    const c = checks() || [];
    const passed = c.filter((ch) => ch.conclusion === "success").length;
    const failed = c.filter((ch) => ch.conclusion === "failure").length;
    const pending = c.filter((ch) => ch.status !== "completed").length;
    return { passed, failed, pending, total: c.length };
  };

  return (
    <div class="checks-tab">
      <Show when={checks.loading}>
        <div class="p-4 text-center text-sm text-[var(--text-secondary)]">Loading checks...</div>
      </Show>

      <Show when={!checks.loading && checks()?.length === 0}>
        <div class="p-4 text-center text-sm text-[var(--text-secondary)]">No checks found</div>
      </Show>

      <Show when={!checks.loading && (checks()?.length ?? 0) > 0}>
        <div class="p-3 border-b border-[var(--border-color)]">
          <div class="flex items-center gap-4 text-sm">
            <span class="flex items-center gap-1 text-green-400">
              <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 16 16">
                <path d="M13.78 4.22a.75.75 0 010 1.06l-7.25 7.25a.75.75 0 01-1.06 0L2.22 9.28a.75.75 0 011.06-1.06L6 10.94l6.72-6.72a.75.75 0 011.06 0z" />
              </svg>
              {getSummary().passed} passed
            </span>
            <Show when={getSummary().failed > 0}>
              <span class="flex items-center gap-1 text-red-400">
                <svg class="w-4 h-4" fill="currentColor" viewBox="0 0 16 16">
                  <path d="M3.72 3.72a.75.75 0 011.06 0L8 6.94l3.22-3.22a.75.75 0 111.06 1.06L9.06 8l3.22 3.22a.75.75 0 11-1.06 1.06L8 9.06l-3.22 3.22a.75.75 0 01-1.06-1.06L6.94 8 3.72 4.78a.75.75 0 010-1.06z" />
                </svg>
                {getSummary().failed} failed
              </span>
            </Show>
            <Show when={getSummary().pending > 0}>
              <span class="flex items-center gap-1 text-yellow-400">
                <svg class="w-4 h-4 animate-spin" fill="none" viewBox="0 0 24 24">
                  <circle
                    class="opacity-25"
                    cx="12"
                    cy="12"
                    r="10"
                    stroke="currentColor"
                    stroke-width="4"
                  />
                  <path
                    class="opacity-75"
                    fill="currentColor"
                    d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4z"
                  />
                </svg>
                {getSummary().pending} pending
              </span>
            </Show>
          </div>
        </div>

        <div class="divide-y divide-[var(--border-color)]">
          <For each={checks()}>
            {(check) => (
              <div class="flex items-center gap-3 px-3 py-2 hover:bg-[var(--bg-hover)] transition-colors">
                {getStatusIcon(check.status, check.conclusion)}
                <span class="flex-1 text-sm text-[var(--text-primary)] truncate">{check.name}</span>
                <Show when={check.html_url}>
                  <a
                    href={check.html_url!}
                    target="_blank"
                    rel="noopener noreferrer"
                    class="text-xs text-[var(--accent-color)] hover:underline"
                  >
                    Details
                  </a>
                </Show>
              </div>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};
