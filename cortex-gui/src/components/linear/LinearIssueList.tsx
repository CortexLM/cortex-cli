import { Component, createResource, createSignal, For, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { sessionStore } from "../../stores/sessionStore";
import { submitUserInput } from "../../lib/tauri";

interface LinearTeam {
  id: string;
  name: string;
  key: string;
  description: string | null;
}

interface LinearIssue {
  id: string;
  identifier: string;
  title: string;
  description: string | null;
  priority: number;
  state: {
    id: string;
    name: string;
    type: string;
  };
  assignee: {
    id: string;
    name: string;
    email: string | null;
  } | null;
  createdAt: string;
  updatedAt: string;
  url: string;
}

interface LinearIssueListProps {
  onSelect?: (issue: LinearIssue) => void;
}

export const LinearIssueList: Component<LinearIssueListProps> = () => {
   const [selectedTeamId, setSelectedTeamId] = createSignal<string | null>(null);
   const [creatingSession, setCreatingSession] = createSignal<string | null>(null);

  const [teams] = createResource<LinearTeam[]>(async () => {
    try {
      return await invoke<LinearTeam[]>("linear_get_teams");
    } catch (err) {
      console.error("Failed to fetch teams:", err);
      return [];
    }
  });

  const [issues] = createResource(selectedTeamId, async (teamId) => {
    if (!teamId) return [];
    try {
      return await invoke<LinearIssue[]>("linear_get_issues", { teamId });
    } catch (err) {
      console.error("Failed to fetch issues:", err);
      return [];
    }
  });

  const handleCreateSession = async (issue: LinearIssue, e: Event) => {
    e.stopPropagation();
    setCreatingSession(issue.id);
    try {
      const prompt = await invoke<string>("linear_create_session_from_issue", {
        issueId: issue.id,
      });

      const session = await sessionStore.createSession({
        model: "claude-sonnet-4-20250514",
        cwd: "/root",
        approval_policy: "on-request",
        sandbox_policy: { type: "danger-full-access" },
        reasoning_summary: "none",
      });

       await submitUserInput(session.session_id, [{ type: "text", text: prompt }]);

      sessionStore.setActiveSession(session.session_id);
    } catch (err) {
      console.error("Failed to create session:", err);
    } finally {
      setCreatingSession(null);
    }
  };

  const getPriorityLabel = (priority: number) => {
    switch (priority) {
      case 1:
        return "Urgent";
      case 2:
        return "High";
      case 3:
        return "Medium";
      case 4:
        return "Low";
      default:
        return "No Priority";
    }
  };

  const getPriorityColor = (priority: number) => {
    switch (priority) {
      case 1:
        return "text-destructive bg-destructive/10";
      case 2:
        return "text-destructive bg-destructive/10";
      case 3:
        return "text-primary bg-primary/10";
      case 4:
        return "text-muted-foreground bg-secondary";
      default:
        return "text-muted-foreground bg-secondary";
    }
  };

  return (
    <div class="flex flex-col h-full">
      <div class="p-4 border-b border-border">
        <label class="block text-xs font-medium text-muted-foreground mb-1.5">Select Team</label>
        <select
          class="w-full rounded-md border border-border bg-background px-3 py-2 text-sm focus:outline-none focus:ring-2 focus:ring-primary"
          value={selectedTeamId() || ""}
          onChange={(e) => setSelectedTeamId(e.currentTarget.value)}
          disabled={teams.loading}
        >
          <option value="">Select a team...</option>
          <For each={teams()}>
            {(team) => (
              <option value={team.id}>
                {team.name} ({team.key})
              </option>
            )}
          </For>
        </select>
      </div>

      <div class="flex-1 overflow-y-auto p-4 space-y-2">
        <Show when={issues.loading}>
          <div class="flex justify-center py-8">
            <div class="animate-spin h-6 w-6 border-2 border-primary border-t-transparent rounded-full"></div>
          </div>
        </Show>

        <Show when={!issues.loading && selectedTeamId() && issues()?.length === 0}>
          <div class="text-center py-8 text-muted-foreground text-sm">
            No issues found for this team.
          </div>
        </Show>

        <For each={issues()}>
          {(issue) => (
            <div class="group relative rounded-lg border border-border bg-card p-4 hover:border-primary/50 transition-colors">
              <div class="flex items-start justify-between gap-4">
                <div class="flex-1 min-w-0">
                  <div class="flex items-center gap-2 mb-1">
                    <span class="text-xs font-mono text-muted-foreground">{issue.identifier}</span>
                    <span
                      class={`text-[10px] px-1.5 py-0.5 rounded font-medium ${getPriorityColor(issue.priority)}`}
                    >
                      {getPriorityLabel(issue.priority)}
                    </span>
                    <span class="text-[10px] px-1.5 py-0.5 rounded bg-secondary text-muted-foreground">
                      {issue.state.name}
                    </span>
                  </div>
                  <h3 class="text-sm font-medium text-foreground truncate pr-8">{issue.title}</h3>
                  <div class="mt-2 flex items-center gap-3 text-xs text-muted-foreground">
                    <Show when={issue.assignee}>
                      <div class="flex items-center gap-1.5">
                        <div class="w-4 h-4 rounded-full bg-primary/20 flex items-center justify-center text-[9px] font-bold text-primary">
                          {issue.assignee?.name.charAt(0)}
                        </div>
                        <span>{issue.assignee?.name}</span>
                      </div>
                    </Show>
                    <span>{new Date(issue.createdAt).toLocaleDateString()}</span>
                  </div>
                </div>

                <button
                  onClick={(e) => handleCreateSession(issue, e)}
                  disabled={creatingSession() === issue.id}
                  class="opacity-0 group-hover:opacity-100 transition-opacity absolute right-4 top-4 p-2 rounded-md bg-primary text-primary-foreground hover:bg-primary/90 shadow-sm"
                  title="Start Session"
                >
                  <Show
                    when={creatingSession() === issue.id}
                    fallback={
                      <svg
                        xmlns="http://www.w3.org/2000/svg"
                        width="16"
                        height="16"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                      >
                        <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
                      </svg>
                    }
                  >
                    <div class="h-4 w-4 animate-spin border-2 border-current border-t-transparent rounded-full" />
                  </Show>
                </button>
              </div>
            </div>
          )}
        </For>
      </div>
    </div>
  );
};
