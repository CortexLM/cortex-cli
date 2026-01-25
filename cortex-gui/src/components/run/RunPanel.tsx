import { Component, For, Show, createEffect, onCleanup } from "solid-js";
import { listen } from "@tauri-apps/api/event";
import { runStore } from "../../stores/runStore";

interface RunPanelProps {
  sessionId: string;
}

export const RunPanel: Component<RunPanelProps> = (props) => {
  let outputRef: HTMLDivElement | undefined;

  createEffect(() => {
    runStore.setSessionId(props.sessionId);
  });

  // Listen for streaming output
  createEffect(() => {
    const sid = props.sessionId;
    const unlistenStdout = listen<string>(`terminal-stdout-${sid}`, (event) => {
      runStore.appendOutput(event.payload);
    });
    const unlistenStderr = listen<string>(`terminal-stderr-${sid}`, (event) => {
      runStore.appendOutput(`[stderr] ${event.payload}`);
    });

    onCleanup(() => {
      unlistenStdout.then((fn) => fn());
      unlistenStderr.then((fn) => fn());
    });
  });

  // Auto-scroll to bottom
  createEffect(() => {
    if (runStore.output.length && outputRef) {
      outputRef.scrollTop = outputRef.scrollHeight;
    }
  });

  const statusColor = () => {
    switch (runStore.status) {
      case "stopped":
        return "text-[var(--text-tertiary)]";
      case "starting":
        return "text-yellow-400";
      case "running":
        return "text-green-400";
      case "error":
        return "text-red-400";
    }
  };

  const statusIcon = () => {
    switch (runStore.status) {
      case "stopped":
        return "○";
      case "starting":
        return "◐";
      case "running":
        return "●";
      case "error":
        return "✕";
    }
  };

  return (
    <div class="run-panel flex flex-col h-full">
      <div class="flex items-center justify-between p-3 border-b border-[var(--border-color)]">
        <div class="flex items-center gap-2">
          <span class={`text-lg ${statusColor()}`}>{statusIcon()}</span>
          <h3 class="text-sm font-medium text-[var(--text-primary)]">Run</h3>
          <Show when={runStore.isRunning && runStore.url}>
            <a
              href={runStore.url!}
              target="_blank"
              class="text-xs text-[var(--accent-color)] hover:underline"
            >
              :{runStore.port}
            </a>
          </Show>
        </div>
        <div class="flex items-center gap-2">
          <Show when={!runStore.isRunning}>
            <button
              onClick={() => runStore.start()}
              disabled={runStore.status === "starting"}
              class="px-3 py-1 text-xs rounded bg-green-600 text-white hover:bg-green-700 disabled:opacity-50 transition-colors"
            >
              Start
            </button>
          </Show>
          <Show when={runStore.isRunning}>
            <button
              onClick={() => runStore.stop()}
              class="px-3 py-1 text-xs rounded bg-red-600 text-white hover:bg-red-700 transition-colors"
            >
              Stop
            </button>
          </Show>
        </div>
      </div>

      <div class="p-3 border-b border-[var(--border-color)]">
        <input
          type="text"
          value={runStore.command}
          onInput={(e) => runStore.setCommand(e.currentTarget.value)}
          disabled={runStore.isRunning}
          placeholder="Run command (e.g., npm run dev)"
          class="w-full px-3 py-2 text-sm rounded bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] placeholder:text-[var(--text-tertiary)] disabled:opacity-50 focus:border-[var(--accent-color)] focus:outline-none font-mono"
        />
      </div>

      <div
        ref={outputRef}
        class="flex-1 overflow-y-auto p-3 bg-[var(--bg-secondary)] font-mono text-xs"
      >
        <Show when={runStore.output.length === 0}>
          <div class="text-[var(--text-tertiary)]">
            No output yet. Click Start to run your command.
          </div>
        </Show>
        <For each={runStore.output}>
          {(line) => (
            <div
              class={`whitespace-pre-wrap ${
                line.startsWith("[stderr]") ? "text-red-400" : "text-[var(--text-primary)]"
              }`}
            >
              {line}
            </div>
          )}
        </For>
        <Show when={runStore.error}>
          <div class="text-red-400 mt-2">Error: {runStore.error}</div>
        </Show>
      </div>

      <div class="p-2 border-t border-[var(--border-color)] flex items-center justify-between text-xs text-[var(--text-tertiary)]">
        <span>PORT: {runStore.port || "N/A"}</span>
        <button
          onClick={() => runStore.clearOutput()}
          class="hover:text-[var(--text-primary)] transition-colors"
        >
          Clear
        </button>
      </div>
    </div>
  );
};
