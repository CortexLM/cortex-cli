import { For, type JSX } from "solid-js";

interface SkeletonProps {
  width?: string;
  height?: string;
  class?: string;
  variant?: "text" | "circular" | "rectangular";
}

/**
 * Skeleton loading placeholder component
 * Displays an animated placeholder while content is loading
 */
export function Skeleton(props: SkeletonProps): JSX.Element {
  const baseClass = "animate-pulse bg-muted rounded";

  const variantClass = (): string => {
    switch (props.variant) {
      case "circular":
        return "rounded-full";
      case "text":
        return "rounded h-4";
      default:
        return "";
    }
  };

  return (
    <div
      class={`${baseClass} ${variantClass()} ${props.class || ""}`}
      style={{
        width: props.width || "100%",
        height: props.height || (props.variant === "text" ? "1em" : "100%"),
      }}
    />
  );
}

/**
 * Skeleton for chat message loading state
 */
export function MessageSkeleton(): JSX.Element {
  return (
    <div class="flex gap-3 p-4">
      <Skeleton variant="circular" width="40px" height="40px" />
      <div class="flex-1 space-y-2">
        <Skeleton variant="text" width="120px" />
        <Skeleton variant="text" width="80%" />
        <Skeleton variant="text" width="60%" />
      </div>
    </div>
  );
}

const SESSION_SKELETON_ITEMS = [0, 1, 2, 3, 4];

/**
 * Skeleton for session list loading state
 */
export function SessionListSkeleton(): JSX.Element {
  return (
    <div class="space-y-2 p-4">
      <For each={SESSION_SKELETON_ITEMS}>
        {(index) => (
          <div class="flex items-center gap-3" data-index={index}>
            <Skeleton variant="circular" width="32px" height="32px" />
            <div class="flex-1">
              <Skeleton variant="text" width="70%" />
              <Skeleton variant="text" width="40%" class="mt-1" />
            </div>
          </div>
        )}
      </For>
    </div>
  );
}

/**
 * Skeleton for code block loading state
 */
export function CodeBlockSkeleton(): JSX.Element {
  return (
    <div class="rounded-lg bg-muted p-4 space-y-2">
      <Skeleton variant="text" width="30%" />
      <Skeleton variant="text" width="90%" />
      <Skeleton variant="text" width="75%" />
      <Skeleton variant="text" width="85%" />
      <Skeleton variant="text" width="60%" />
    </div>
  );
}

const FILE_TREE_SKELETON_ITEMS = [0, 1, 2, 3, 4, 5, 6, 7];

/**
 * Skeleton for file tree loading state
 */
export function FileTreeSkeleton(): JSX.Element {
  return (
    <div class="space-y-1 p-2">
      <For each={FILE_TREE_SKELETON_ITEMS}>
        {(index) => (
          <div
            class="flex items-center gap-2"
            style={{ "padding-left": `${(index % 3) * 16}px` }}
            data-index={index}
          >
            <Skeleton variant="rectangular" width="16px" height="16px" />
            <Skeleton variant="text" width={`${60 + (index % 4) * 10}%`} />
          </div>
        )}
      </For>
    </div>
  );
}
