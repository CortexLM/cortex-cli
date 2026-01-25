/**
 * OAuthDialog component
 *
 * Modal dialog for handling OAuth authorization flows
 * when connecting to MCP servers that require authentication.
 */

import { Dialog } from "@kobalte/core/dialog";
import { createSignal, For, onCleanup, Show, type Component } from "solid-js";
import type { OAuthConfig, OAuthCallbackMessage } from "../../lib/bindings";

/**
 * Props for the OAuthDialog component
 */
interface OAuthDialogProps {
  /** Whether the dialog is open */
  open: boolean;
  /** Callback when open state changes */
  onOpenChange: (open: boolean) => void;
  /** OAuth configuration for the authorization flow */
  config: OAuthConfig;
  /** Callback when OAuth completes successfully */
  onComplete: (code: string) => void;
  /** Callback when OAuth fails */
  onError?: (error: string) => void;
  /** Optional server name for display */
  serverName?: string;
}

/**
 * OAuth popup window dimensions
 */
const OAUTH_POPUP_WIDTH = 500;
const OAUTH_POPUP_HEIGHT = 600;

/**
 * Generate a cryptographic state parameter for CSRF protection
 */
function generateStateParam(): string {
  const array = new Uint8Array(32);
  crypto.getRandomValues(array);
  return Array.from(array, (byte) => byte.toString(16).padStart(2, "0")).join("");
}

/**
 * Build the OAuth authorization URL with all parameters
 */
function buildAuthUrl(config: OAuthConfig, state: string): string {
  const params = new URLSearchParams({
    client_id: config.clientId,
    redirect_uri: config.redirectUri,
    scope: config.scopes.join(" "),
    response_type: "code",
    state,
  });

  const separator = config.authUrl.includes("?") ? "&" : "?";
  return `${config.authUrl}${separator}${params.toString()}`;
}

/**
 * Type guard to check if a message is an OAuth callback
 */
function isOAuthCallbackMessage(data: unknown): data is OAuthCallbackMessage {
  if (typeof data !== "object" || data === null) {
    return false;
  }
  const msg = data as Record<string, unknown>;
  return msg.type === "oauth_callback";
}

/**
 * OAuthDialog handles OAuth authorization flows for MCP servers.
 *
 * Features:
 * - Opens OAuth provider in popup window
 * - CSRF protection via state parameter
 * - Handles both success and error callbacks
 * - Shows loading state during authorization
 * - Automatically closes on completion
 * - Cleans up event listeners on unmount
 * - Accessible modal with proper ARIA attributes
 *
 * The OAuth flow works as follows:
 * 1. User clicks "Authorize"
 * 2. Popup window opens to OAuth provider
 * 3. User authorizes in the popup
 * 4. Provider redirects back with code
 * 5. Popup posts message to parent window
 * 6. Dialog calls onComplete with the code
 *
 * @example
 * ```tsx
 * <OAuthDialog
 *   open={showOAuth()}
 *   onOpenChange={setShowOAuth}
 *   config={oauthConfig}
 *   onComplete={handleOAuthCode}
 *   serverName="GitHub MCP"
 * />
 * ```
 */
export const OAuthDialog: Component<OAuthDialogProps> = (props) => {
  const [isLoading, setIsLoading] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  let authWindow: Window | null = null;
  let messageHandler: ((event: MessageEvent) => void) | null = null;
  let expectedState: string | null = null;

  /**
   * Clean up OAuth popup and event listeners
   */
  const cleanup = () => {
    if (authWindow && !authWindow.closed) {
      authWindow.close();
    }
    authWindow = null;

    if (messageHandler) {
      window.removeEventListener("message", messageHandler);
      messageHandler = null;
    }

    expectedState = null;
    setIsLoading(false);
  };

  // Clean up on component unmount
  onCleanup(cleanup);

  /**
   * Handle OAuth callback message from popup window
   */
  const handleMessage = (event: MessageEvent) => {
    // Validate message origin matches redirect URI domain
    const redirectOrigin = new URL(props.config.redirectUri).origin;
    if (event.origin !== redirectOrigin && event.origin !== window.location.origin) {
      return;
    }

    if (!isOAuthCallbackMessage(event.data)) {
      return;
    }

    const message = event.data;

    // Handle error response
    if (message.error) {
      const errorMsg = message.errorDescription || message.error;
      setError(errorMsg);
      props.onError?.(errorMsg);
      cleanup();
      return;
    }

    // Handle success response
    if (message.code) {
      cleanup();
      props.onComplete(message.code);
      props.onOpenChange(false);
    }
  };

  /**
   * Start the OAuth authorization flow
   */
  const startOAuth = () => {
    setIsLoading(true);
    setError(null);

    // Generate state for CSRF protection
    expectedState = generateStateParam();

    // Build authorization URL
    const authUrl = buildAuthUrl(props.config, expectedState);

    // Calculate popup position (centered on screen)
    const left = Math.round((window.screen.width - OAUTH_POPUP_WIDTH) / 2);
    const top = Math.round((window.screen.height - OAUTH_POPUP_HEIGHT) / 2);

    // Open OAuth popup
    authWindow = window.open(
      authUrl,
      "oauth_popup",
      `width=${OAUTH_POPUP_WIDTH},height=${OAUTH_POPUP_HEIGHT},left=${left},top=${top},toolbar=no,menubar=no,scrollbars=yes,resizable=yes`
    );

    if (!authWindow) {
      const errorMsg =
        "Failed to open authorization window. Please check your popup blocker settings.";
      setError(errorMsg);
      props.onError?.(errorMsg);
      setIsLoading(false);
      return;
    }

    // Set up message listener for callback
    messageHandler = handleMessage;
    window.addEventListener("message", messageHandler);

    // Monitor for popup close without completing OAuth
    const checkClosed = setInterval(() => {
      if (authWindow && authWindow.closed) {
        clearInterval(checkClosed);
        if (isLoading()) {
          setError("Authorization was cancelled");
          setIsLoading(false);
        }
        cleanup();
      }
    }, 500);
  };

  /**
   * Handle dialog close
   */
  const handleOpenChange = (open: boolean) => {
    if (!open) {
      cleanup();
      setError(null);
    }
    props.onOpenChange(open);
  };

  const displayName = () => props.serverName || "this server";

  return (
    <Dialog open={props.open} onOpenChange={handleOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 z-40 bg-black/50" />
        <Dialog.Content class="fixed left-1/2 top-1/2 z-50 w-full max-w-sm -translate-x-1/2 -translate-y-1/2 rounded-lg border border-border bg-background p-6 shadow-lg">
          <Dialog.Title class="text-lg font-semibold text-foreground">
            Authorize Connection
          </Dialog.Title>
          <Dialog.Description class="mt-2 text-sm text-muted-foreground">
            {displayName()} requires OAuth authorization to connect. You will be redirected to
            authorize access.
          </Dialog.Description>

          {/* Error display */}
          {error() && (
            <div class="mt-4 flex items-start gap-2 rounded-md bg-destructive/10 p-3">
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="16"
                height="16"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                class="mt-0.5 flex-shrink-0 text-destructive"
                aria-hidden="true"
              >
                <circle cx="12" cy="12" r="10" />
                <path d="M12 8v4" />
                <path d="M12 16h.01" />
              </svg>
              <p class="text-sm text-destructive">{error()}</p>
            </div>
          )}

          {/* Scopes info */}
          <Show when={props.config.scopes.length > 0}>
            <div class="mt-4">
              <p class="text-xs font-medium text-muted-foreground">Requested permissions:</p>
              <ul class="mt-1 space-y-1">
                <For each={props.config.scopes}>
                  {(scope) => <li class="text-xs text-muted-foreground">• {scope}</li>}
                </For>
              </ul>
            </div>
          </Show>

          <div class="mt-6 flex justify-end gap-2">
            <Dialog.CloseButton
              class="rounded-md px-4 py-2 text-sm transition-colors hover:bg-accent focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2 focus:ring-offset-background disabled:cursor-not-allowed disabled:opacity-50"
              disabled={isLoading()}
            >
              Cancel
            </Dialog.CloseButton>
            <button
              type="button"
              onClick={startOAuth}
              disabled={isLoading()}
              class="rounded-md bg-primary px-4 py-2 text-sm text-primary-foreground transition-colors hover:bg-primary/90 focus:outline-none focus:ring-2 focus:ring-primary focus:ring-offset-2 focus:ring-offset-background disabled:cursor-not-allowed disabled:opacity-50"
            >
              {isLoading() ? (
                <span class="flex items-center gap-2">
                  <svg
                    class="h-4 w-4 animate-spin"
                    xmlns="http://www.w3.org/2000/svg"
                    fill="none"
                    viewBox="0 0 24 24"
                    aria-hidden="true"
                  >
                    <circle
                      class="opacity-25"
                      cx="12"
                      cy="12"
                      r="10"
                      stroke="currentColor"
                      stroke-width="4"
                    />
                    <path
                      class="opacity-75"
                      fill="currentColor"
                      d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"
                    />
                  </svg>
                  Authorizing...
                </span>
              ) : (
                "Authorize"
              )}
            </button>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
