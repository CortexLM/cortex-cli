import { Component, createSignal } from "solid-js";
import { attachmentsStore } from "../../stores/attachmentsStore";

export const AttachmentButton: Component = () => {
  let fileInput: HTMLInputElement | undefined;
  const [isDragging, setIsDragging] = createSignal(false);

  const handleClick = () => {
    fileInput?.click();
  };

  const handleChange = (e: Event) => {
    const input = e.target as HTMLInputElement;
    if (input.files) {
      attachmentsStore.addFiles(input.files);
      input.value = ""; // Reset for same file re-upload
    }
  };

  const handleDrop = (e: DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
    if (e.dataTransfer?.files) {
      attachmentsStore.addFiles(e.dataTransfer.files);
    }
  };

  const handleDragOver = (e: DragEvent) => {
    e.preventDefault();
    setIsDragging(true);
  };

  const handleDragLeave = () => {
    setIsDragging(false);
  };

  const handlePaste = (e: ClipboardEvent) => {
    const items = e.clipboardData?.items;
    if (!items) return;

    const files: File[] = [];
    for (const item of items) {
      if (item.kind === "file") {
        const file = item.getAsFile();
        if (file) files.push(file);
      }
    }
    if (files.length > 0) {
      attachmentsStore.addFiles(files);
    }
  };

  // Listen for paste events globally
  document.addEventListener("paste", handlePaste);

  return (
    <div
      class={`attachment-button ${isDragging() ? "ring-2 ring-[var(--accent-color)]" : ""}`}
      onDrop={handleDrop}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
    >
      <input
        ref={fileInput}
        type="file"
        multiple
        accept="image/*,.pdf,.txt,.md,.json,.csv,.xlsx"
        class="hidden"
        onChange={handleChange}
      />
      <button
        onClick={handleClick}
        class="p-2 rounded-lg hover:bg-[var(--bg-hover)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition-colors"
        title="Attach file (or paste/drop)"
      >
        <svg class="w-5 h-5" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M15.172 7l-6.586 6.586a2 2 0 102.828 2.828l6.414-6.586a4 4 0 00-5.656-5.656l-6.415 6.585a6 6 0 108.486 8.486L20.5 13"
          />
        </svg>
      </button>
    </div>
  );
};
