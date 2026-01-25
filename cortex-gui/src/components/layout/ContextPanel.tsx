import { Component, createResource, createSignal, For, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { ScriptsPanel } from "../scripts/ScriptsPanel";
import { LinearIssueList } from "../linear/LinearIssueList";
import { LinearAuthDialog } from "../linear/LinearAuthDialog";

type TabId = "notes" | "files" | "terminal" | "scripts" | "linear";

interface Tab {
  id: TabId;
  label: string;
  icon: string;
}

interface ContextPanelProps {
  onClose: () => void;
}

const TABS: Tab[] = [
  {
    id: "notes",
    label: "Notes",
    icon: "M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z",
  },
  {
    id: "files",
    label: "Files",
    icon: "M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z",
  },
  {
    id: "terminal",
    label: "Terminal",
    icon: "M8 9l3 3-3 3m5 0h3M5 20h14a2 2 0 002-2V6a2 2 0 00-2-2H5a2 2 0 00-2 2v12a2 2 0 002 2z",
  },
  {
    id: "scripts",
    label: "Scripts",
    icon: "M10 20l4-16m4 4l4 4-4 4M6 16l-4-4 4-4",
  },
  {
    id: "linear",
    label: "Linear",
    icon: "M12 2L2 7l10 5 10-5-10-5Z M2 17l10 5 10-5 M2 12l10 5 10-5",
  },
];

export const ContextPanel: Component<ContextPanelProps> = (props) => {
  const [activeTab, setActiveTab] = createSignal<TabId>("notes");
  const [showLinearAuth, setShowLinearAuth] = createSignal(false);

  const [isLinearAuthenticated, { refetch: refetchLinearAuth }] = createResource(async () => {
    try {
      return await invoke<boolean>("linear_check_auth");
    } catch {
      return false;
    }
  });

  const handleTabChange = (tabId: TabId): void => {
    setActiveTab(tabId);
  };

  const handleKeyDown = (event: KeyboardEvent, tabId: TabId): void => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      handleTabChange(tabId);
    }
  };

  return (
    <aside
      class="flex w-[350px] flex-col border-l border-border bg-card"
      aria-label="Context panel"
    >
      <div class="flex h-12 items-center justify-between border-b border-border px-3">
        <h2 class="text-sm font-semibold text-foreground">Context</h2>
        <button
          type="button"
          onClick={() => props.onClose()}
          class="flex h-8 w-8 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground transition-colors duration-150 focus:outline-none focus:ring-2 focus:ring-ring"
          aria-label="Close context panel"
          title="Close panel (⌘B)"
        >
          <svg
            class="h-4 w-4"
            fill="none"
            stroke="currentColor"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M6 18L18 6M6 6l12 12"
            />
          </svg>
        </button>
      </div>

      <div class="border-b border-border" role="tablist" aria-label="Context panel tabs">
        <div class="flex overflow-x-auto scrollbar-hide">
          <For each={TABS}>
            {(tab) => (
              <button
                type="button"
                role="tab"
                id={`tab-${tab.id}`}
                aria-selected={activeTab() === tab.id}
                aria-controls={`panel-${tab.id}`}
                tabIndex={activeTab() === tab.id ? 0 : -1}
                onClick={() => handleTabChange(tab.id)}
                onKeyDown={(e) => handleKeyDown(e, tab.id)}
                class={`flex flex-1 min-w-[70px] items-center justify-center gap-1.5 border-b-2 px-3 py-2.5 text-xs font-medium transition-colors duration-150 ${
                  activeTab() === tab.id
                    ? "border-primary text-foreground"
                    : "border-transparent text-muted-foreground hover:border-border hover:text-foreground"
                }`}
              >
                <svg
                  class="h-4 w-4"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    stroke-width="2"
                    d={tab.icon}
                  />
                </svg>
                <span>{tab.label}</span>
              </button>
            )}
          </For>
        </div>
      </div>

      <div class="flex-1 overflow-y-auto">
        <Show when={activeTab() === "notes"}>
          <div role="tabpanel" id="panel-notes" aria-labelledby="tab-notes" class="p-4">
            <div class="flex flex-col items-center justify-center py-8 text-center">
              <div class="mb-3 flex h-12 w-12 items-center justify-center rounded-lg bg-secondary border border-border">
                <svg
                  class="h-6 w-6 text-muted-foreground"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    stroke-width="1.5"
                    d="M11 5H6a2 2 0 00-2 2v11a2 2 0 002 2h11a2 2 0 002-2v-5m-1.414-9.414a2 2 0 112.828 2.828L11.828 15H9v-2.828l8.586-8.586z"
                  />
                </svg>
              </div>
              <h3 class="mb-1 text-sm font-medium text-foreground">No notes yet</h3>
              <p class="text-xs text-muted-foreground">
                Notes from your conversation will appear here
              </p>
            </div>
          </div>
        </Show>

        <Show when={activeTab() === "files"}>
          <div role="tabpanel" id="panel-files" aria-labelledby="tab-files" class="p-4">
            <div class="flex flex-col items-center justify-center py-8 text-center">
              <div class="mb-3 flex h-12 w-12 items-center justify-center rounded-lg bg-secondary border border-border">
                <svg
                  class="h-6 w-6 text-muted-foreground"
                  fill="none"
                  stroke="currentColor"
                  viewBox="0 0 24 24"
                  aria-hidden="true"
                >
                  <path
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    stroke-width="1.5"
                    d="M3 7v10a2 2 0 002 2h14a2 2 0 002-2V9a2 2 0 00-2-2h-6l-2-2H5a2 2 0 00-2 2z"
                  />
                </svg>
              </div>
              <h3 class="mb-1 text-sm font-medium text-foreground">No files referenced</h3>
              <p class="text-xs text-muted-foreground">
                Files mentioned in the conversation will appear here
              </p>
            </div>
          </div>
        </Show>

        <Show when={activeTab() === "terminal"}>
          <div
            role="tabpanel"
            id="panel-terminal"
            aria-labelledby="tab-terminal"
            class="flex h-full flex-col"
          >
            <div class="flex-1 bg-background p-2 font-mono text-xs">
              <div class="flex items-center gap-1 text-muted-foreground">
                <span class="text-primary">$</span>
                <span class="animate-pulse">_</span>
              </div>
            </div>
          </div>
        </Show>

        <Show when={activeTab() === "scripts"}>
          <div
            role="tabpanel"
            id="panel-scripts"
            aria-labelledby="tab-scripts"
            class="flex h-full flex-col"
          >
            <ScriptsPanel />
          </div>
        </Show>

        <Show when={activeTab() === "linear"}>
          <div
            role="tabpanel"
            id="panel-linear"
            aria-labelledby="tab-linear"
            class="flex h-full flex-col"
          >
            <Show
              when={isLinearAuthenticated()}
              fallback={
                <div class="flex flex-col items-center justify-center h-full p-6 text-center">
                  <div class="mb-4 p-4 rounded-full bg-secondary border border-border">
                    <svg
                      xmlns="http://www.w3.org/2000/svg"
                      width="32"
                      height="32"
                      viewBox="0 0 24 24"
                      fill="none"
                      stroke="currentColor"
                      stroke-width="2"
                      stroke-linecap="round"
                      stroke-linejoin="round"
                      class="text-muted-foreground"
                    >
                      <path d="M12 2L2 7l10 5 10-5-10-5Z" />
                      <path d="m2 17 10 5 10-5" />
                      <path d="m2 12 10 5 10-5" />
                    </svg>
                  </div>
                  <h3 class="text-lg font-semibold mb-2 text-foreground">Connect Linear</h3>
                  <p class="text-sm text-muted-foreground mb-6">
                    Connect your Linear workspace to browse issues and start sessions directly from
                    tasks.
                  </p>
                  <button
                    onClick={() => setShowLinearAuth(true)}
                    class="rounded-md bg-primary px-4 py-2 text-sm font-medium text-primary-foreground hover:bg-primary/90 transition-colors"
                  >
                    Connect Workspace
                  </button>
                </div>
              }
            >
              <LinearIssueList />
            </Show>
          </div>
        </Show>
      </div>

      <LinearAuthDialog
        open={showLinearAuth()}
        onOpenChange={setShowLinearAuth}
        onAuthenticated={() => refetchLinearAuth()}
      />
    </aside>
  );
};
