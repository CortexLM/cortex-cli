import { Component, createSignal, createEffect, For, Show, onCleanup } from "solid-js";
import { invoke } from "@tauri-apps/api/core";

interface FileInfo {
  path: string;
  name: string;
  extension: string | null;
  is_dir: boolean;
}

interface FileMentionProps {
  sessionId: string;
  query: string;
  position: { top: number; left: number };
  onSelect: (filePath: string) => void;
  onClose: () => void;
}

export const FileMention: Component<FileMentionProps> = (props) => {
  const [files, setFiles] = createSignal<FileInfo[]>([]);
  const [selectedIndex, setSelectedIndex] = createSignal(0);
  const [isLoading, setIsLoading] = createSignal(false);
  let containerRef: HTMLDivElement | undefined;

  // Search files when query changes
  createEffect(() => {
    const query = props.query;
    if (query.length === 0) {
      setFiles([]);
      return;
    }

    setIsLoading(true);
    invoke<FileInfo[]>("fuzzy_search_files", {
      sessionId: props.sessionId,
      query,
      limit: 10,
    })
      .then((results) => {
        setFiles(results);
        setSelectedIndex(0);
      })
      .catch((err) => {
        console.error("[FileMention] Search failed:", err);
        setFiles([]);
      })
      .finally(() => {
        setIsLoading(false);
      });
  });

  // Keyboard navigation
  const handleKeyDown = (e: KeyboardEvent) => {
    const fileList = files();

    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        setSelectedIndex((i) => Math.min(i + 1, fileList.length - 1));
        break;
      case "ArrowUp":
        e.preventDefault();
        setSelectedIndex((i) => Math.max(i - 1, 0));
        break;
      case "Enter":
      case "Tab":
        e.preventDefault();
        if (fileList[selectedIndex()]) {
          props.onSelect(fileList[selectedIndex()].path);
        }
        break;
      case "Escape":
        e.preventDefault();
        props.onClose();
        break;
    }
  };

  createEffect(() => {
    document.addEventListener("keydown", handleKeyDown);
    onCleanup(() => document.removeEventListener("keydown", handleKeyDown));
  });

  // Click outside to close
  const handleClickOutside = (e: MouseEvent) => {
    if (containerRef && !containerRef.contains(e.target as Node)) {
      props.onClose();
    }
  };

  createEffect(() => {
    document.addEventListener("mousedown", handleClickOutside);
    onCleanup(() => document.removeEventListener("mousedown", handleClickOutside));
  });

  const getFileIcon = (file: FileInfo) => {
    if (file.is_dir) {
      return (
        <svg class="w-4 h-4 text-yellow-400" fill="currentColor" viewBox="0 0 20 20">
          <path d="M2 6a2 2 0 012-2h5l2 2h5a2 2 0 012 2v6a2 2 0 01-2 2H4a2 2 0 01-2-2V6z" />
        </svg>
      );
    }

    const ext = file.extension?.toLowerCase();
    const colorClass = getExtensionColor(ext);

    return (
      <svg class={`w-4 h-4 ${colorClass}`} fill="none" stroke="currentColor" viewBox="0 0 24 24">
        <path
          stroke-linecap="round"
          stroke-linejoin="round"
          stroke-width="2"
          d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z"
        />
      </svg>
    );
  };

  const getExtensionColor = (ext: string | undefined): string => {
    switch (ext) {
      case "ts":
      case "tsx":
        return "text-blue-400";
      case "js":
      case "jsx":
        return "text-yellow-400";
      case "rs":
        return "text-orange-400";
      case "py":
        return "text-green-400";
      case "md":
        return "text-gray-400";
      case "json":
        return "text-purple-400";
      case "css":
      case "scss":
        return "text-pink-400";
      default:
        return "text-[var(--text-secondary)]";
    }
  };

  const highlightMatch = (text: string, query: string) => {
    if (!query) return text;

    const lowerText = text.toLowerCase();
    const lowerQuery = query.toLowerCase();
    const index = lowerText.indexOf(lowerQuery);

    if (index === -1) return text;

    return (
      <>
        {text.slice(0, index)}
        <span class="bg-yellow-500/30 text-yellow-300">
          {text.slice(index, index + query.length)}
        </span>
        {text.slice(index + query.length)}
      </>
    );
  };

  return (
    <div
      ref={containerRef}
      class="file-mention absolute z-50 w-80 max-h-64 overflow-y-auto rounded-lg bg-[var(--bg-primary)] border border-[var(--border-color)] shadow-xl"
      style={{
        top: `${props.position.top}px`,
        left: `${props.position.left}px`,
      }}
    >
      <Show when={isLoading()}>
        <div class="p-3 text-center text-sm text-[var(--text-secondary)]">Searching...</div>
      </Show>

      <Show when={!isLoading() && files().length === 0 && props.query.length > 0}>
        <div class="p-3 text-center text-sm text-[var(--text-secondary)]">No files found</div>
      </Show>

      <Show when={!isLoading() && files().length > 0}>
        <div class="py-1">
          <For each={files()}>
            {(file, index) => (
              <button
                class={`w-full flex items-center gap-2 px-3 py-2 text-left transition-colors ${
                  index() === selectedIndex()
                    ? "bg-[var(--accent-color)]/20 text-[var(--text-primary)]"
                    : "text-[var(--text-secondary)] hover:bg-[var(--bg-hover)]"
                }`}
                onClick={() => props.onSelect(file.path)}
                onMouseEnter={() => setSelectedIndex(index())}
              >
                {getFileIcon(file)}
                <div class="flex-1 min-w-0">
                  <div class="text-sm font-medium truncate">
                    {highlightMatch(file.name, props.query)}
                  </div>
                  <div class="text-xs text-[var(--text-tertiary)] truncate">{file.path}</div>
                </div>
              </button>
            )}
          </For>
        </div>
      </Show>

      <div class="px-3 py-2 border-t border-[var(--border-color)] text-xs text-[var(--text-tertiary)]">
        <span class="mr-2">↑↓ navigate</span>
        <span class="mr-2">↵ select</span>
        <span>esc close</span>
      </div>
    </div>
  );
};
