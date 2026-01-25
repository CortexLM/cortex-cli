import { Component, For, Show, createEffect } from "solid-js";
import { attachmentsStore, Attachment } from "../../stores/attachmentsStore";

interface AttachmentPreviewProps {
  sessionId: string;
}

export const AttachmentPreview: Component<AttachmentPreviewProps> = (props) => {
  createEffect(() => {
    attachmentsStore.setSessionId(props.sessionId);
  });

  const formatSize = (bytes: number) => {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
  };

  const typeIcon = (type: Attachment["type"]) => {
    switch (type) {
      case "image":
        return (
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M4 16l4.586-4.586a2 2 0 012.828 0L16 16m-2-2l1.586-1.586a2 2 0 012.828 0L20 14m-6-6h.01M6 20h12a2 2 0 002-2V6a2 2 0 00-2-2H6a2 2 0 00-2 2v12a2 2 0 002 2z"
            />
          </svg>
        );
      case "pdf":
        return (
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M7 21h10a2 2 0 002-2V9.414a1 1 0 00-.293-.707l-5.414-5.414A1 1 0 0012.586 3H7a2 2 0 00-2 2v14a2 2 0 002 2z"
            />
          </svg>
        );
      default:
        return (
          <svg class="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
            />
          </svg>
        );
    }
  };

  return (
    <Show when={attachmentsStore.hasAttachments}>
      <div class="attachment-preview flex flex-wrap gap-2 p-2 border-t border-[var(--border-color)]">
        <For each={attachmentsStore.attachments}>
          {(attachment) => (
            <div class="relative group flex items-center gap-2 px-2 py-1.5 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)]">
              <Show
                when={attachment.type === "image" && attachment.dataUrl}
                fallback={
                  <span class="text-[var(--text-secondary)]">{typeIcon(attachment.type)}</span>
                }
              >
                <img
                  src={attachment.dataUrl}
                  alt={attachment.name}
                  class="w-8 h-8 rounded object-cover"
                />
              </Show>

              <div class="flex flex-col">
                <span class="text-xs text-[var(--text-primary)] max-w-[120px] truncate">
                  {attachment.name}
                </span>
                <span class="text-[10px] text-[var(--text-tertiary)]">
                  {formatSize(attachment.size)}
                </span>
              </div>

              <button
                onClick={() => attachmentsStore.removeAttachment(attachment.id)}
                class="absolute -top-1 -right-1 w-4 h-4 rounded-full bg-red-500 text-white flex items-center justify-center opacity-0 group-hover:opacity-100 transition-opacity"
              >
                <svg class="w-3 h-3" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                  <path
                    stroke-linecap="round"
                    stroke-linejoin="round"
                    stroke-width="2"
                    d="M6 18L18 6M6 6l12 12"
                  />
                </svg>
              </button>
            </div>
          )}
        </For>

        <Show when={attachmentsStore.error}>
          <div class="text-xs text-red-400">{attachmentsStore.error}</div>
        </Show>
      </div>
    </Show>
  );
};
