import { Component, createSignal, Show } from "solid-js";
import * as tauri from "../../lib/tauri";

interface ImportDialogProps {
  isOpen: boolean;
  onClose: () => void;
  onImported?: (sessionId: string) => void;
}

export const ImportDialog: Component<ImportDialogProps> = (props) => {
  const [importData, setImportData] = createSignal("");
  const [isImporting, setIsImporting] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  const handleFileSelect = async (e: Event) => {
    const input = e.target as HTMLInputElement;
    const file = input.files?.[0];
    if (!file) return;

    try {
      const content = await file.text();
      setImportData(content);
      setError(null);
    } catch {
      setError("Failed to read file");
    }
  };

  const handleImport = async () => {
    const data = importData();
    if (!data.trim()) {
      setError("Please provide import data");
      return;
    }

    setIsImporting(true);
    setError(null);

    try {
      const sessionId = await tauri.importSession(data);
      props.onImported?.(sessionId);
      props.onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to import session");
    } finally {
      setIsImporting(false);
    }
  };

  return (
    <Show when={props.isOpen}>
      <div
        class="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
        onClick={props.onClose}
      >
        <div
          class="w-full max-w-lg p-6 rounded-xl bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-xl"
          onClick={(e) => e.stopPropagation()}
        >
          <div class="flex items-center justify-between mb-4">
            <h2 class="text-lg font-semibold text-[var(--text-primary)]">Import Session</h2>
            <button
              onClick={props.onClose}
              class="p-1 rounded hover:bg-[var(--bg-hover)] text-[var(--text-secondary)]"
            >
              <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  stroke-width="2"
                  d="M6 18L18 6M6 6l12 12"
                />
              </svg>
            </button>
          </div>

          <Show when={error()}>
            <div class="mb-4 p-3 rounded-lg bg-red-500/10 text-red-400 text-sm">{error()}</div>
          </Show>

          <div class="mb-4">
            <label class="block text-sm font-medium text-[var(--text-secondary)] mb-2">
              Import from File
            </label>
            <input
              type="file"
              accept=".json"
              onChange={handleFileSelect}
              class="w-full px-3 py-2 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] text-sm file:mr-4 file:py-1 file:px-3 file:rounded file:border-0 file:bg-[var(--accent-color)] file:text-white"
            />
          </div>

          <div class="mb-4">
            <label class="block text-sm font-medium text-[var(--text-secondary)] mb-2">
              Or paste JSON data
            </label>
            <textarea
              value={importData()}
              onInput={(e) => setImportData(e.currentTarget.value)}
              placeholder='{"conversation": [...], "metadata": {...}}'
              class="w-full h-32 px-3 py-2 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] text-sm resize-none"
            />
          </div>

          <button
            onClick={handleImport}
            disabled={isImporting() || !importData().trim()}
            class="w-full py-2 px-4 rounded-lg bg-[var(--accent-color)] text-white font-medium hover:opacity-90 disabled:opacity-50"
          >
            {isImporting() ? "Importing..." : "Import Session"}
          </button>
        </div>
      </div>
    </Show>
  );
};
