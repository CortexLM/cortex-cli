/**
 * Performance utilities for Cortex GUI
 * Provides debounce, throttle, lazy loading, and performance measurement
 */

/**
 * Debounce function for input handlers
 * Delays execution until after the specified delay has elapsed since the last call
 */
export function debounce<T extends (...args: unknown[]) => void>(
  fn: T,
  delay: number
): (...args: Parameters<T>) => void {
  let timeoutId: ReturnType<typeof setTimeout>;
  return (...args: Parameters<T>) => {
    clearTimeout(timeoutId);
    timeoutId = setTimeout(() => fn(...args), delay);
  };
}

/**
 * Throttle function for scroll/resize handlers
 * Ensures function is called at most once per specified time limit
 */
export function throttle<T extends (...args: unknown[]) => void>(
  fn: T,
  limit: number
): (...args: Parameters<T>) => void {
  let inThrottle = false;
  return (...args: Parameters<T>) => {
    if (!inThrottle) {
      fn(...args);
      inThrottle = true;
      setTimeout(() => (inThrottle = false), limit);
    }
  };
}

/**
 * Request idle callback with fallback for browsers that don't support it
 * Schedules work during browser idle periods
 */
export function requestIdleCallback(callback: () => void, options?: { timeout?: number }): number {
  if ("requestIdleCallback" in window) {
    return window.requestIdleCallback(callback, options);
  }
  return setTimeout(callback, options?.timeout || 1) as unknown as number;
}

/**
 * Cancel a previously scheduled idle callback
 */
export function cancelIdleCallback(id: number): void {
  if ("cancelIdleCallback" in window) {
    window.cancelIdleCallback(id);
  } else {
    clearTimeout(id);
  }
}

/**
 * Lazy load a component with caching
 * Only loads the component once and caches the result
 */
export function lazyComponent<T>(loader: () => Promise<{ default: T }>): () => Promise<T> {
  let cached: T | null = null;
  return async () => {
    if (cached) return cached;
    const module = await loader();
    cached = module.default;
    return cached;
  };
}

/**
 * Measure and log performance for operations that exceed frame budget
 * Returns a function to call when the operation completes
 */
export function measurePerformance(label: string): () => void {
  const start = performance.now();
  return () => {
    const duration = performance.now() - start;
    if (duration > 16) {
      // More than 1 frame (16.67ms at 60fps)
      console.warn(`[PERF] ${label}: ${duration.toFixed(2)}ms`);
    }
  };
}

/**
 * Batch multiple DOM reads or writes to avoid layout thrashing
 * Executes all reads first, then all writes
 */
export function batchDOMOperations<T>(
  reads: (() => T)[],
  writes: ((results: T[]) => void)[]
): void {
  // Execute all reads first
  const results = reads.map((read) => read());

  // Then execute all writes
  requestAnimationFrame(() => {
    writes.forEach((write) => write(results));
  });
}
