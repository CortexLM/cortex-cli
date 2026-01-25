import { createMemo, createSignal, untrack } from "solid-js";

/**
 * Create a memoized value that only updates when the deep comparison fails
 * Uses JSON.stringify for comparison by default, or custom equals function
 */
export function createDeepMemo<T>(fn: () => T, equals?: (a: T, b: T) => boolean): () => T {
  const [value, setValue] = createSignal<T>(untrack(fn));

  createMemo(() => {
    const newValue = fn();
    const currentValue = untrack(value);

    const isEqual = equals
      ? equals(currentValue, newValue)
      : JSON.stringify(currentValue) === JSON.stringify(newValue);

    if (!isEqual) {
      setValue(() => newValue);
    }
  });

  return value;
}

interface LRUCache<K, V> {
  get: (key: K) => V | undefined;
  set: (key: K, value: V) => void;
  has: (key: K) => boolean;
  clear: () => void;
  size: () => number;
}

/**
 * Create an LRU (Least Recently Used) cache for memoizing expensive computations
 * Automatically evicts oldest entries when max size is reached
 */
export function createLRUCache<K, V>(maxSize: number): LRUCache<K, V> {
  const cache = new Map<K, V>();

  return {
    get(key: K): V | undefined {
      const value = cache.get(key);
      if (value !== undefined) {
        // Move to end (most recently used)
        cache.delete(key);
        cache.set(key, value);
      }
      return value;
    },
    set(key: K, value: V): void {
      if (cache.has(key)) {
        cache.delete(key);
      } else if (cache.size >= maxSize) {
        // Delete oldest entry (first in map)
        const firstKey = cache.keys().next().value;
        if (firstKey !== undefined) {
          cache.delete(firstKey);
        }
      }
      cache.set(key, value);
    },
    has(key: K): boolean {
      return cache.has(key);
    },
    clear(): void {
      cache.clear();
    },
    size(): number {
      return cache.size;
    },
  };
}

/**
 * Create a memoized function that caches results based on arguments
 * Uses LRU cache to prevent memory leaks
 */
export function memoize<TArgs extends unknown[], TResult>(
  fn: (...args: TArgs) => TResult,
  options?: {
    maxSize?: number;
    keyFn?: (...args: TArgs) => string;
  }
): (...args: TArgs) => TResult {
  const defaultKeyFn = (...args: TArgs): string => JSON.stringify(args);
  const { maxSize = 100, keyFn = defaultKeyFn } = options ?? {};
  const cache = createLRUCache<string, TResult>(maxSize);

  return (...args: TArgs): TResult => {
    const key = keyFn(...args);
    const cached = cache.get(key);
    if (cached !== undefined) {
      return cached;
    }
    const result = fn(...args);
    cache.set(key, result);
    return result;
  };
}
