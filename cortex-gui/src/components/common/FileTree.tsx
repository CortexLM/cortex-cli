import { createSignal, For, Show, type Component } from "solid-js";

/**
 * Represents a node in the file system tree
 */
export interface FileNode {
  /** Display name of the file or directory */
  name: string;
  /** Full path to the file or directory */
  path: string;
  /** Node type: file or directory */
  type: "file" | "directory";
  /** Child nodes (for directories only) */
  children?: FileNode[];
}

/**
 * Returns an emoji icon based on file extension or node type
 */
function getFileIcon(node: FileNode, isExpanded: boolean): string {
  if (node.type === "directory") {
    return isExpanded ? "📂" : "📁";
  }

  const ext = node.name.split(".").pop()?.toLowerCase();
  const iconMap: Record<string, string> = {
    ts: "🔷",
    tsx: "⚛️",
    js: "🟨",
    jsx: "⚛️",
    rs: "🦀",
    py: "🐍",
    go: "🔵",
    md: "📝",
    json: "📋",
    toml: "⚙️",
    yaml: "⚙️",
    yml: "⚙️",
    html: "🌐",
    css: "🎨",
    scss: "🎨",
  };

  return iconMap[ext ?? ""] ?? "📄";
}

/**
 * Props for the FileTree component
 */
interface FileTreeProps {
  /** Root node of the file tree */
  root: FileNode;
  /** Callback when a file is selected */
  onSelect?: (path: string) => void;
}

/**
 * FileTree renders a navigable file system tree structure.
 *
 * Features:
 * - Expandable/collapsible directories
 * - Auto-expand directories up to depth 2
 * - File type icons based on extension
 * - Click to select files
 * - Keyboard accessible
 */
export const FileTree: Component<FileTreeProps> = (props) => {
  return (
    <div class="text-sm" role="tree" aria-label="File tree">
      <FileTreeNode node={props.root} onSelect={props.onSelect} depth={0} />
    </div>
  );
};

/**
 * Props for the FileTreeNode component
 */
interface FileTreeNodeProps {
  /** The file/directory node to render */
  node: FileNode;
  /** Callback when a file is selected */
  onSelect?: (path: string) => void;
  /** Current depth in the tree (for indentation and auto-expand) */
  depth: number;
}

/**
 * FileTreeNode renders a single node in the file tree with its children.
 * Directories auto-expand if depth < 2 for better initial visibility.
 */
const FileTreeNode: Component<FileTreeNodeProps> = (props) => {
  // Depth is captured once at component creation - it's a structural property that never changes
  // eslint-disable-next-line solid/reactivity -- depth is intentionally captured at creation time
  const depth = props.depth;
  // Auto-expand directories at shallow depths
  const [expanded, setExpanded] = createSignal(depth < 2);

  const icon = () => getFileIcon(props.node, expanded());

  // Compute indentation based on depth (captured at creation)
  const paddingLeft = () => `${depth * 16 + 8}px`;

  const handleClick = () => {
    if (props.node.type === "directory") {
      setExpanded(!expanded());
    } else {
      props.onSelect?.(props.node.path);
    }
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      handleClick();
    }
  };

  // Sort children: directories first, then files, alphabetically within each group
  const sortedChildren = () => {
    if (!props.node.children) return [];
    return [...props.node.children].sort((a, b) => {
      if (a.type !== b.type) {
        return a.type === "directory" ? -1 : 1;
      }
      return a.name.localeCompare(b.name);
    });
  };

  // Compute next depth for children
  const childDepth = depth + 1;

  return (
    <div role="treeitem" aria-expanded={props.node.type === "directory" ? expanded() : undefined}>
      <button
        type="button"
        class="flex w-full items-center gap-1 rounded px-2 py-1 hover:bg-accent"
        style={{ "padding-left": paddingLeft() }}
        onClick={handleClick}
        onKeyDown={handleKeyDown}
      >
        <span aria-hidden="true">{icon()}</span>
        <span class="truncate">{props.node.name}</span>
      </button>

      <Show when={props.node.type === "directory" && expanded()}>
        <div role="group">
          <For each={sortedChildren()}>
            {(child) => <FileTreeNode node={child} onSelect={props.onSelect} depth={childDepth} />}
          </For>
        </div>
      </Show>
    </div>
  );
};
