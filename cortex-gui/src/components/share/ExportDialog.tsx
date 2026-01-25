import { Component, createSignal, Show, For } from "solid-js";
import * as tauri from "../../lib/tauri";

interface ExportDialogProps {
  sessionId: string;
  isOpen: boolean;
  onClose: () => void;
}

const EXPORT_FORMATS: { id: tauri.ExportFormat; name: string; description: string }[] = [
  { id: "json", name: "JSON", description: "Full data export for backup or import" },
  { id: "markdown", name: "Markdown", description: "Readable format for documentation" },
  { id: "text", name: "Plain Text", description: "Simple text format" },
];

export const ExportDialog: Component<ExportDialogProps> = (props) => {
  const [selectedFormat, setSelectedFormat] = createSignal<tauri.ExportFormat>("json");
  const [isExporting, setIsExporting] = createSignal(false);
  const [exportedContent, setExportedContent] = createSignal<string | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  const handleExport = async () => {
    setIsExporting(true);
    setError(null);

    try {
      const result = await tauri.exportSession(props.sessionId, selectedFormat());
      setExportedContent(result.content);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to export session");
    } finally {
      setIsExporting(false);
    }
  };

  const handleDownload = () => {
    const content = exportedContent();
    if (!content) return;

    const format = selectedFormat();
    const ext = format === "json" ? "json" : format === "markdown" ? "md" : "txt";
    const mimeType = format === "json" ? "application/json" : "text/plain";

    const blob = new Blob([content], { type: mimeType });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `session-export.${ext}`;
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleCopy = async () => {
    const content = exportedContent();
    if (!content) return;

    try {
      await navigator.clipboard.writeText(content);
    } catch {
      setError("Failed to copy to clipboard");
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
            <h2 class="text-lg font-semibold text-[var(--text-primary)]">Export Session</h2>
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

          <Show when={!exportedContent()}>
            <div class="mb-4">
              <label class="block text-sm font-medium text-[var(--text-secondary)] mb-2">
                Export Format
              </label>
              <div class="space-y-2">
                <For each={EXPORT_FORMATS}>
                  {(format) => (
                    <button
                      class={`w-full flex items-start p-3 rounded-lg border transition-colors ${
                        selectedFormat() === format.id
                          ? "border-[var(--accent-color)] bg-[var(--accent-color)]/10"
                          : "border-[var(--border-color)] hover:border-[var(--border-hover)]"
                      }`}
                      onClick={() => setSelectedFormat(format.id)}
                    >
                      <div class="text-left">
                        <div class="text-sm font-medium text-[var(--text-primary)]">
                          {format.name}
                        </div>
                        <div class="text-xs text-[var(--text-secondary)]">{format.description}</div>
                      </div>
                    </button>
                  )}
                </For>
              </div>
            </div>
            <button
              onClick={handleExport}
              disabled={isExporting()}
              class="w-full py-2 px-4 rounded-lg bg-[var(--accent-color)] text-white font-medium hover:opacity-90 disabled:opacity-50"
            >
              {isExporting() ? "Exporting..." : "Export"}
            </button>
          </Show>

          <Show when={exportedContent()}>
            <div class="mb-4">
              <label class="block text-sm font-medium text-[var(--text-secondary)] mb-2">
                Export Preview
              </label>
              <pre class="p-3 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-xs text-[var(--text-primary)] overflow-auto max-h-64">
                {exportedContent()}
              </pre>
            </div>
            <div class="flex gap-2">
              <button
                onClick={handleDownload}
                class="flex-1 py-2 px-4 rounded-lg bg-[var(--accent-color)] text-white font-medium hover:opacity-90"
              >
                Download
              </button>
              <button
                onClick={handleCopy}
                class="py-2 px-4 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                Copy
              </button>
              <button
                onClick={() => setExportedContent(null)}
                class="py-2 px-4 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)]"
              >
                Back
              </button>
            </div>
          </Show>
        </div>
      </div>
    </Show>
  );
};
