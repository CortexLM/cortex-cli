import { Component, createSignal, Show } from "solid-js";
import { Dialog } from "@kobalte/core/dialog";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-shell";

interface LinearAuthDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onAuthenticated: () => void;
}

export const LinearAuthDialog: Component<LinearAuthDialogProps> = (props) => {
  const [isLoading, setIsLoading] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);
  const [authCode, setAuthCode] = createSignal("");
  const [step, setStep] = createSignal<"start" | "code">("start");

  const CLIENT_ID = "cortex-gui";
  const REDIRECT_URI = "http://localhost:1420/auth/linear/callback";

  const handleStartAuth = async () => {
    setIsLoading(true);
    setError(null);
    try {
      const state = crypto.randomUUID();
      const url = await invoke<string>("linear_auth_url", {
        clientId: CLIENT_ID,
        redirectUri: REDIRECT_URI,
        state,
      });
      await open(url);
      setStep("code");
    } catch (err) {
      setError(String(err));
    } finally {
      setIsLoading(false);
    }
  };

  const handleVerify = async () => {
    if (!authCode()) return;

    setIsLoading(true);
    setError(null);
    try {
      await invoke("linear_exchange_token", {
        code: authCode(),
        clientId: CLIENT_ID,
        clientSecret: "",
        redirectUri: REDIRECT_URI,
      });
      props.onAuthenticated();
      props.onOpenChange(false);
    } catch (err) {
      setError(String(err));
    } finally {
      setIsLoading(false);
    }
  };

  const handleManualToken = async () => {
    if (!authCode()) return;

    setIsLoading(true);
    setError(null);
    try {
      if (authCode().startsWith("lin_api_")) {
        await invoke("linear_set_token", { token: authCode() });
        props.onAuthenticated();
        props.onOpenChange(false);
      } else {
        await handleVerify();
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setIsLoading(false);
    }
  };

  return (
    <Dialog open={props.open} onOpenChange={props.onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay class="fixed inset-0 z-50 bg-black/50 backdrop-blur-sm" />
        <Dialog.Content class="fixed left-1/2 top-1/2 z-50 w-full max-w-md -translate-x-1/2 -translate-y-1/2 rounded-xl border border-border bg-card p-6 shadow-xl shadow-black/20">
          <div class="flex items-center justify-between mb-4">
            <Dialog.Title class="text-lg font-semibold text-foreground">
              Connect Linear
            </Dialog.Title>
            <Dialog.CloseButton class="text-muted-foreground hover:text-foreground transition-colors">
              <svg
                xmlns="http://www.w3.org/2000/svg"
                width="20"
                height="20"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
              >
                <path d="M18 6 6 18" />
                <path d="m6 6 12 12" />
              </svg>
            </Dialog.CloseButton>
          </div>

          <Dialog.Description class="text-sm text-muted-foreground mb-6">
            Connect your Linear workspace to browse issues and create sessions.
          </Dialog.Description>

          <Show when={error()}>
            <div class="mb-4 p-3 rounded-lg bg-destructive/10 text-destructive text-sm border border-destructive/20">
              {error()}
            </div>
          </Show>

          <div class="space-y-4">
            <Show
              when={step() === "code"}
              fallback={
                <button
                  onClick={handleStartAuth}
                  disabled={isLoading()}
                  class="w-full flex items-center justify-center gap-2 rounded-lg bg-primary px-4 py-2.5 text-sm font-medium text-primary-foreground hover:bg-primary/90 transition-colors disabled:opacity-50"
                >
                  {isLoading() ? "Opening Browser..." : "Authorize with Linear"}
                </button>
              }
            >
              <div class="space-y-3">
                <div class="text-sm text-muted-foreground">
                  1. Authorize in the browser window.
                  <br />
                  2. Copy the code from the redirect URL.
                  <br />
                  3. Paste it below:
                </div>
                <input
                  type="text"
                  value={authCode()}
                  onInput={(e) => setAuthCode(e.currentTarget.value)}
                  placeholder="Paste code or API key (lin_api_...)"
                  class="w-full rounded-lg border border-border bg-secondary px-3 py-2 text-sm text-foreground placeholder:text-muted-foreground focus:outline-none focus:ring-2 focus:ring-primary/50"
                />
                <button
                  onClick={handleManualToken}
                  disabled={isLoading() || !authCode()}
                  class="w-full rounded-lg bg-primary px-4 py-2.5 text-sm font-medium text-primary-foreground hover:bg-primary/90 transition-colors disabled:opacity-50"
                >
                  {isLoading() ? "Verifying..." : "Connect"}
                </button>
                <button
                  onClick={() => setStep("start")}
                  class="w-full text-xs text-muted-foreground hover:text-foreground underline"
                >
                  Back to start
                </button>
              </div>
            </Show>

            <div class="relative">
              <div class="absolute inset-0 flex items-center">
                <span class="w-full border-t border-border" />
              </div>
              <div class="relative flex justify-center text-xs uppercase">
                <span class="bg-card px-2 text-muted-foreground">Or</span>
              </div>
            </div>

            <div class="text-center">
              <button
                onClick={() => setStep("code")}
                class="text-xs text-muted-foreground hover:text-foreground underline"
              >
                Enter Personal API Key manually
              </button>
            </div>
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog>
  );
};
