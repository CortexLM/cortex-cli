import { Component, createSignal, Show, onMount, For } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Play, Package, Archive } from "../common/Icons";
import { sessionStore } from "../../stores/sessionStore";

interface ScriptOutput {
  success: boolean;
  exit_code: number | null;
  output: string;
  error: string | null;
}

type ScriptType = "setup" | "run" | "archive";

export const ScriptsPanel: Component = () => {
  const [scriptsExist, setScriptsExist] = createSignal(false);
  const [output, setOutput] = createSignal<string[]>([]);
  const [isRunning, setIsRunning] = createSignal<ScriptType | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  onMount(async () => {
    const sessionId = sessionStore.activeSession?.session_id;
    if (!sessionId) return;

    try {
      const exists = await invoke<boolean>("check_scripts_exist", { sessionId });
      setScriptsExist(exists);

      const outputUnlisten = await listen<string>(`script-output-${sessionId}`, (event) => {
        setOutput((prev) => [...prev, event.payload]);
      });

      const errorUnlisten = await listen<string>(`script-error-${sessionId}`, (event) => {
        setOutput((prev) => [...prev, `ERROR: ${event.payload}`]);
      });

      return () => {
        outputUnlisten();
        errorUnlisten();
      };
    } catch (e) {
      console.error("Failed to check scripts:", e);
    }
  });

  const runScript = async (type: ScriptType) => {
    const sessionId = sessionStore.activeSession?.session_id;
    if (!sessionId) return;

    setIsRunning(type);
    setOutput([]);
    setError(null);

    try {
      const commandMap = {
        setup: "run_setup_script",
        run: "run_dev_script",
        archive: "run_archive_script",
      };

      const result = await invoke<ScriptOutput>(commandMap[type], { sessionId });

      if (!result.success) {
        setError(result.error || "Script failed");
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setIsRunning(null);
    }
  };

  return (
    <div class="flex flex-col h-full">
      <div class="p-4 border-b border-border">
        <h3 class="text-sm font-medium text-foreground mb-3">Workspace Scripts</h3>

        <Show
          when={scriptsExist()}
          fallback={
            <div class="text-sm text-muted-foreground p-4 bg-secondary border border-border rounded-lg">
              <p class="mb-2">No scripts configured</p>
              <p class="text-xs">
                Create <code class="px-1 py-0.5 bg-muted rounded">.cortex/scripts.json</code> in
                your workspace
              </p>
            </div>
          }
        >
          <div class="flex flex-col gap-2">
            <button
              onClick={() => runScript("setup")}
              disabled={isRunning() !== null}
              class="flex items-center gap-2 px-3 py-2 rounded-md bg-card border border-border text-foreground hover:bg-card/80 transition-colors duration-150 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              <Package size={16} />
              <span class="text-sm font-medium">Setup</span>
              <Show when={isRunning() === "setup"}>
                <span class="ml-auto text-xs text-muted-foreground animate-pulse">Running...</span>
              </Show>
            </button>

            <button
              onClick={() => runScript("run")}
              disabled={isRunning() !== null}
              class="flex items-center gap-2 px-3 py-2 rounded-md bg-primary text-primary-foreground hover:bg-primary/90 transition-colors duration-150 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              <Play size={16} />
              <span class="text-sm font-medium">Run Dev</span>
              <Show when={isRunning() === "run"}>
                <span class="ml-auto text-xs animate-pulse">Running...</span>
              </Show>
            </button>

            <button
              onClick={() => runScript("archive")}
              disabled={isRunning() !== null}
              class="flex items-center gap-2 px-3 py-2 rounded-md bg-card border border-border text-foreground hover:bg-card/80 transition-colors duration-150 disabled:opacity-50 disabled:cursor-not-allowed"
            >
              <Archive size={16} />
              <span class="text-sm font-medium">Archive</span>
              <Show when={isRunning() === "archive"}>
                <span class="ml-auto text-xs text-muted-foreground animate-pulse">Running...</span>
              </Show>
            </button>
          </div>
        </Show>
      </div>

      <div class="flex-1 overflow-y-auto p-4">
        <Show when={error()}>
          <div class="mb-4 p-3 rounded-md bg-destructive/10 border border-destructive text-destructive text-sm">
            {error()}
          </div>
        </Show>

        <Show when={output().length > 0}>
          <div class="font-mono text-xs bg-background border border-border rounded-md p-3 space-y-1">
            <For each={output()}>
              {(line) => (
                <div class={line.startsWith("ERROR:") ? "text-destructive" : "text-foreground"}>
                  {line}
                </div>
              )}
            </For>
          </div>
        </Show>

        <Show when={output().length === 0 && !error()}>
          <div class="flex items-center justify-center h-full text-muted-foreground text-sm">
            Script output will appear here
          </div>
        </Show>
      </div>
    </div>
  );
};
