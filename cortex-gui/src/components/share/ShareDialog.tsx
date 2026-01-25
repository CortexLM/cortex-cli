import { Component, createSignal, Show } from "solid-js";
import * as tauri from "../../lib/tauri";

interface ShareDialogProps {
  sessionId: string;
  isOpen: boolean;
  onClose: () => void;
}

export const ShareDialog: Component<ShareDialogProps> = (props) => {
  const [shareUrl, setShareUrl] = createSignal<string | null>(null);
  const [isSharing, setIsSharing] = createSignal(false);
  const [isShared, setIsShared] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [copied, setCopied] = createSignal(false);

  const handleShare = async () => {
    setIsSharing(true);
    setError(null);

    try {
      const result = await tauri.shareSession(props.sessionId);
      setShareUrl(result.url);
      setIsShared(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to share session");
    } finally {
      setIsSharing(false);
    }
  };

  const handleUnshare = async () => {
    setIsSharing(true);
    setError(null);

    try {
      await tauri.unshareSession(props.sessionId);
      setShareUrl(null);
      setIsShared(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to unshare session");
    } finally {
      setIsSharing(false);
    }
  };

  const handleCopy = async () => {
    const url = shareUrl();
    if (!url) return;

    try {
      await navigator.clipboard.writeText(url);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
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
          class="w-full max-w-md p-6 rounded-xl bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-xl"
          onClick={(e) => e.stopPropagation()}
        >
          <div class="flex items-center justify-between mb-4">
            <h2 class="text-lg font-semibold text-[var(--text-primary)]">Share Session</h2>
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

          <Show when={!isShared()}>
            <div class="text-sm text-[var(--text-secondary)] mb-4">
              Share this conversation with others. They will be able to view the conversation but
              not interact with it.
            </div>
            <button
              onClick={handleShare}
              disabled={isSharing()}
              class="w-full py-2 px-4 rounded-lg bg-[var(--accent-color)] text-white font-medium hover:opacity-90 disabled:opacity-50 transition-opacity"
            >
              {isSharing() ? "Sharing..." : "Create Share Link"}
            </button>
          </Show>

          <Show when={isShared() && shareUrl()}>
            <div class="mb-4">
              <label class="block text-sm font-medium text-[var(--text-secondary)] mb-2">
                Share URL
              </label>
              <div class="flex gap-2">
                <input
                  type="text"
                  value={shareUrl() || ""}
                  readonly
                  class="flex-1 px-3 py-2 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] text-sm"
                />
                <button
                  onClick={handleCopy}
                  class="px-3 py-2 rounded-lg bg-[var(--bg-secondary)] border border-[var(--border-color)] text-[var(--text-primary)] hover:bg-[var(--bg-hover)] transition-colors"
                >
                  {copied() ? "Copied!" : "Copy"}
                </button>
              </div>
            </div>
            <button
              onClick={handleUnshare}
              disabled={isSharing()}
              class="w-full py-2 px-4 rounded-lg bg-red-500/10 text-red-400 font-medium hover:bg-red-500/20 disabled:opacity-50 transition-colors"
            >
              {isSharing() ? "Revoking..." : "Revoke Share Link"}
            </button>
          </Show>
        </div>
      </div>
    </Show>
  );
};
