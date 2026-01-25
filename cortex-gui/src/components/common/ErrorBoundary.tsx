/**
 * Error Boundary component
 *
 * Catches JavaScript errors anywhere in the child component tree,
 * logs the error, and displays a fallback UI.
 */

import { Component, ErrorBoundary as SolidErrorBoundary, JSX } from "solid-js";

/**
 * Props for the ErrorFallback component
 */
interface ErrorFallbackProps {
  /** The error that was caught */
  error: Error;
  /** Function to reset the error boundary and retry rendering */
  reset: () => void;
}

/**
 * Default fallback UI displayed when an error is caught
 */
function ErrorFallback(props: ErrorFallbackProps): JSX.Element {
  return (
    <div class="flex h-full items-center justify-center p-8">
      <div class="max-w-md text-center">
        <div class="text-4xl mb-4">😵</div>
        <h2 class="text-xl font-semibold mb-2">Something went wrong</h2>
        <p class="text-muted-foreground mb-4">
          {props.error.message || "An unexpected error occurred"}
        </p>
        <div class="flex gap-2 justify-center">
          <button
            onClick={() => props.reset()}
            class="rounded-md bg-primary px-4 py-2 text-primary-foreground"
          >
            Try again
          </button>
          <button
            onClick={() => window.location.reload()}
            class="rounded-md border border-border px-4 py-2 hover:bg-accent"
          >
            Reload app
          </button>
        </div>
        {import.meta.env.DEV && (
          <pre class="mt-4 text-left text-xs bg-muted p-4 rounded overflow-auto max-h-40">
            {props.error.stack}
          </pre>
        )}
      </div>
    </div>
  );
}

/**
 * Props for the ErrorBoundary component
 */
interface ErrorBoundaryProps {
  /** Child elements to render */
  children: JSX.Element;
  /** Optional custom fallback renderer */
  fallback?: (err: Error, reset: () => void) => JSX.Element;
}

/**
 * ErrorBoundary wraps components to catch and handle runtime errors gracefully.
 *
 * Features:
 * - Catches errors in child component tree
 * - Displays user-friendly error message
 * - Provides retry and reload options
 * - Shows stack trace in development mode
 *
 * @example
 * ```tsx
 * <ErrorBoundary>
 *   <MyComponent />
 * </ErrorBoundary>
 *
 * // With custom fallback
 * <ErrorBoundary fallback={(err, reset) => <MyCustomError error={err} onRetry={reset} />}>
 *   <MyComponent />
 * </ErrorBoundary>
 * ```
 */
export const ErrorBoundary: Component<ErrorBoundaryProps> = (props) => {
  return (
    <SolidErrorBoundary
      fallback={(err, reset) =>
        props.fallback ? props.fallback(err, reset) : <ErrorFallback error={err} reset={reset} />
      }
    >
      {props.children}
    </SolidErrorBoundary>
  );
};
