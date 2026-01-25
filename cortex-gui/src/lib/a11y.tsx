import { onMount, onCleanup, type Component } from "solid-js";

/** ID for the screen reader announcer element */
const ANNOUNCER_ID = "sr-announcer";

/**
 * Traps focus within a container element (useful for modals and dialogs).
 * Automatically focuses the first focusable element and cycles through
 * focusable elements when Tab is pressed.
 *
 * @param containerRef - Accessor function returning the container element
 */
export function useFocusTrap(containerRef: () => HTMLElement | undefined): void {
  onMount(() => {
    const container = containerRef();
    if (!container) {
      return;
    }

    const focusableSelector =
      'button, [href], input, select, textarea, [tabindex]:not([tabindex="-1"])';
    const focusableElements = container.querySelectorAll<HTMLElement>(focusableSelector);

    if (focusableElements.length === 0) {
      return;
    }

    const firstElement = focusableElements[0];
    const lastElement = focusableElements[focusableElements.length - 1];

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Tab") {
        return;
      }

      if (e.shiftKey && document.activeElement === firstElement) {
        e.preventDefault();
        lastElement.focus();
      } else if (!e.shiftKey && document.activeElement === lastElement) {
        e.preventDefault();
        firstElement.focus();
      }
    };

    container.addEventListener("keydown", handleKeyDown);
    firstElement.focus();

    onCleanup(() => {
      container.removeEventListener("keydown", handleKeyDown);
    });
  });
}

/**
 * Creates the screen reader announcer element if it doesn't exist
 * @returns The announcer HTMLElement
 */
function createAnnouncer(): HTMLElement {
  const announcer = document.createElement("div");
  announcer.id = ANNOUNCER_ID;
  announcer.setAttribute("aria-live", "polite");
  announcer.setAttribute("aria-atomic", "true");
  announcer.className = "sr-only";
  document.body.appendChild(announcer);
  return announcer;
}

/**
 * Announces a message to screen readers using ARIA live regions.
 *
 * @param message - The message to announce
 * @param priority - 'polite' waits for user to finish, 'assertive' interrupts immediately
 */
export function announce(message: string, priority: "polite" | "assertive" = "polite"): void {
  if (typeof document === "undefined") {
    return;
  }

  const existingAnnouncer = document.getElementById(ANNOUNCER_ID);
  const announcer = existingAnnouncer || createAnnouncer();

  announcer.setAttribute("aria-live", priority);
  announcer.textContent = message;

  // Clear after announcement to allow the same message to be announced again
  const clearDelay = 1000;
  setTimeout(() => {
    announcer.textContent = "";
  }, clearDelay);
}

/**
 * Listens for the Escape key and triggers a callback.
 * Useful for closing modals, menus, and other dismissible elements.
 *
 * @param onEscape - Callback to invoke when Escape is pressed
 */
export function useEscapeKey(onEscape: () => void): void {
  onMount(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onEscape();
      }
    };
    window.addEventListener("keydown", handler);
    onCleanup(() => window.removeEventListener("keydown", handler));
  });
}

/**
 * SkipLink provides keyboard users a way to bypass navigation
 * and jump directly to the main content area.
 *
 * Should be placed at the beginning of the page, typically as
 * the first focusable element.
 *
 * Usage:
 * ```tsx
 * <SkipLink />
 * <nav>...</nav>
 * <main id="main-content">...</main>
 * ```
 */
export const SkipLink: Component = () => {
  return (
    <a
      href="#main-content"
      class="sr-only focus:not-sr-only focus:absolute focus:top-4 focus:left-4 focus:z-50 focus:rounded focus:bg-primary focus:px-4 focus:py-2 focus:text-primary-foreground"
    >
      Skip to main content
    </a>
  );
};
