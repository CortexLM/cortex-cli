import { createSignal, type Accessor } from "solid-js";

/**
 * Orientation options for keyboard navigation
 */
export type NavigationOrientation = "horizontal" | "vertical" | "both";

/**
 * Configuration options for keyboard navigation
 */
export interface KeyboardNavOptions {
  /** Accessor function that returns the list of focusable elements */
  items: () => HTMLElement[];
  /** Direction of navigation: horizontal, vertical, or both */
  orientation?: NavigationOrientation;
  /** Whether navigation wraps around at the ends */
  loop?: boolean;
  /** Callback when an item is selected (Enter or Space) */
  onSelect?: (index: number) => void;
}

/**
 * Return type for the useKeyboardNavigation hook
 */
export interface KeyboardNavResult {
  /** Current focused item index (-1 if none focused) */
  focusedIndex: Accessor<number>;
  /** Manually set the focused index */
  setFocusedIndex: (index: number) => void;
  /** Keyboard event handler to attach to the container */
  handleKeyDown: (e: KeyboardEvent) => void;
  /** Props generator for individual items */
  getItemProps: (index: number) => {
    tabIndex: number;
    onFocus: () => void;
  };
}

/**
 * Provides keyboard navigation functionality for lists, menus, and other collections.
 *
 * Supports:
 * - Arrow key navigation (vertical, horizontal, or both)
 * - Home/End keys for jumping to first/last item
 * - Enter/Space for selection
 * - Optional looping at boundaries
 *
 * @param options - Configuration for the keyboard navigation
 * @returns Object containing navigation state and handlers
 *
 * @example
 * ```tsx
 * const [containerRef, setContainerRef] = createSignal<HTMLElement>();
 * const { focusedIndex, handleKeyDown, getItemProps } = useKeyboardNavigation({
 *   items: () => containerRef()?.querySelectorAll('button') ?? [],
 *   orientation: 'vertical',
 *   loop: true,
 *   onSelect: (index) => console.log('Selected:', index),
 * });
 * ```
 */
export function useKeyboardNavigation(options: KeyboardNavOptions): KeyboardNavResult {
  const [focusedIndex, setFocusedIndexInternal] = createSignal(-1);
  const { orientation = "vertical", loop = true } = options;

  const setFocusedIndex = (index: number) => {
    setFocusedIndexInternal(index);
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    const items = options.items();
    if (items.length === 0) {
      return;
    }

    const current = focusedIndex();
    let next = current;

    const isVertical = orientation === "vertical" || orientation === "both";
    const isHorizontal = orientation === "horizontal" || orientation === "both";

    switch (e.key) {
      case "ArrowDown":
        if (isVertical) {
          e.preventDefault();
          next = loop ? (current + 1) % items.length : Math.min(current + 1, items.length - 1);
        }
        break;
      case "ArrowUp":
        if (isVertical) {
          e.preventDefault();
          next = loop ? (current - 1 + items.length) % items.length : Math.max(current - 1, 0);
        }
        break;
      case "ArrowRight":
        if (isHorizontal) {
          e.preventDefault();
          next = loop ? (current + 1) % items.length : Math.min(current + 1, items.length - 1);
        }
        break;
      case "ArrowLeft":
        if (isHorizontal) {
          e.preventDefault();
          next = loop ? (current - 1 + items.length) % items.length : Math.max(current - 1, 0);
        }
        break;
      case "Home":
        e.preventDefault();
        next = 0;
        break;
      case "End":
        e.preventDefault();
        next = items.length - 1;
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        if (options.onSelect && current >= 0) {
          options.onSelect(current);
        }
        return;
      default:
        return;
    }

    if (next !== current && next >= 0 && next < items.length) {
      setFocusedIndex(next);
      items[next].focus();
    }
  };

  const getItemProps = (index: number) => ({
    tabIndex: focusedIndex() === index ? 0 : -1,
    onFocus: () => setFocusedIndex(index),
  });

  return {
    focusedIndex,
    setFocusedIndex,
    handleKeyDown,
    getItemProps,
  };
}
