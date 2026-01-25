import { createSignal, createEffect, onCleanup } from "solid-js";

export interface VirtualListOptions {
  itemHeight: number;
  overscan?: number;
  containerRef: () => HTMLElement | undefined;
}

interface VirtualItem<T> {
  item: T;
  index: number;
  style: {
    position: "absolute";
    top: string;
    height: string;
    width: string;
  };
}

interface VirtualListResult<T> {
  visibleItems: () => VirtualItem<T>[];
  totalHeight: () => number;
  visibleRange: () => { start: number; end: number };
}

/**
 * Hook for virtualizing long lists to improve rendering performance
 * Only renders items that are visible in the viewport plus overscan buffer
 */
export function useVirtualList<T>(
  items: () => T[],
  options: VirtualListOptions
): VirtualListResult<T> {
  const [scrollTop, setScrollTop] = createSignal(0);
  const [containerHeight, setContainerHeight] = createSignal(0);

  const { itemHeight, overscan = 3 } = options;

  createEffect(() => {
    const container = options.containerRef();
    if (!container) return;

    const handleScroll = () => setScrollTop(container.scrollTop);
    const handleResize = () => setContainerHeight(container.clientHeight);

    container.addEventListener("scroll", handleScroll, { passive: true });
    const observer = new ResizeObserver(handleResize);
    observer.observe(container);
    handleResize();

    onCleanup(() => {
      container.removeEventListener("scroll", handleScroll);
      observer.disconnect();
    });
  });

  const visibleRange = () => {
    const start = Math.max(0, Math.floor(scrollTop() / itemHeight) - overscan);
    const visibleCount = Math.ceil(containerHeight() / itemHeight) + 2 * overscan;
    const end = Math.min(items().length, start + visibleCount);
    return { start, end };
  };

  const visibleItems = (): VirtualItem<T>[] => {
    const { start, end } = visibleRange();
    return items()
      .slice(start, end)
      .map((item, index) => ({
        item,
        index: start + index,
        style: {
          position: "absolute" as const,
          top: `${(start + index) * itemHeight}px`,
          height: `${itemHeight}px`,
          width: "100%",
        },
      }));
  };

  const totalHeight = () => items().length * itemHeight;

  return { visibleItems, totalHeight, visibleRange };
}
