import { JSX, splitProps, Show, createSignal, onMount, onCleanup } from "solid-js";
import { Portal } from "solid-js/web";

export interface ModalProps {
  /** Whether the modal is open */
  open: boolean;
  /** Callback when modal should close */
  onClose: () => void;
  /** Modal title */
  title?: string;
  /** Modal content */
  children: JSX.Element;
  /** Modal size variant */
  size?: "sm" | "md" | "lg";
  /** Footer content (buttons, etc.) */
  footer?: JSX.Element;
  /** Whether clicking overlay closes modal */
  closeOnOverlay?: boolean;
  /** Whether pressing Escape closes modal */
  closeOnEscape?: boolean;
  /** Custom styles for modal container */
  style?: JSX.CSSProperties;
}

export function Modal(props: ModalProps) {
  const [local] = splitProps(props, [
    "open", "onClose", "title", "children", "size", "footer",
    "closeOnOverlay", "closeOnEscape", "style"
  ]);

  const size = () => local.size || "md";
  const closeOnOverlay = () => local.closeOnOverlay !== false;
  const closeOnEscape = () => local.closeOnEscape !== false;

  const sizeStyles: Record<string, JSX.CSSProperties> = {
    sm: { width: "320px", "max-width": "90vw" },
    md: { width: "480px", "max-width": "90vw" },
    lg: { width: "640px", "max-width": "90vw" },
  };

  const handleKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape" && closeOnEscape() && local.open) {
      e.preventDefault();
      local.onClose();
    }
  };

  const handleOverlayClick = (e: MouseEvent) => {
    if (e.target === e.currentTarget && closeOnOverlay()) {
      local.onClose();
    }
  };

  onMount(() => {
    document.addEventListener("keydown", handleKeyDown);
  });

  onCleanup(() => {
    document.removeEventListener("keydown", handleKeyDown);
  });

  const overlayStyle: JSX.CSSProperties = {
    position: "fixed",
    inset: "0",
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    background: "var(--surface-overlay)",
    "backdrop-filter": "blur(4px)",
    "z-index": "2000",
  };

  const modalStyle = (): JSX.CSSProperties => ({
    background: "var(--surface-card)",
    border: "1px solid var(--border-default)",
    "border-radius": "var(--radius-lg)",
    "box-shadow": "var(--shadow-modal)",
    display: "flex",
    "flex-direction": "column",
    "max-height": "80vh",
    overflow: "hidden",
    ...sizeStyles[size()],
    ...local.style,
  });

  const headerStyle: JSX.CSSProperties = {
    display: "flex",
    "align-items": "center",
    "justify-content": "space-between",
    padding: "16px 20px",
    "border-bottom": "1px solid var(--border-default)",
    "flex-shrink": "0",
  };

  const titleStyle: JSX.CSSProperties = {
    "font-family": "var(--jb-font-ui)",
    "font-size": "16px",
    "font-weight": "600",
    color: "var(--text-title)",
    margin: "0",
  };

  const closeButtonStyle: JSX.CSSProperties = {
    display: "flex",
    "align-items": "center",
    "justify-content": "center",
    width: "24px",
    height: "24px",
    background: "transparent",
    border: "none",
    "border-radius": "var(--radius-sm)",
    color: "var(--text-muted)",
    cursor: "pointer",
    transition: "background var(--fabric-transition-fast)",
  };

  const bodyStyle: JSX.CSSProperties = {
    padding: "20px",
    "overflow-y": "auto",
    flex: "1",
    "font-family": "var(--jb-font-ui)",
    "font-size": "var(--jb-text-body-size)",
    color: "var(--text-primary)",
  };

  const footerStyle: JSX.CSSProperties = {
    display: "flex",
    "align-items": "center",
    "justify-content": "flex-end",
    gap: "8px",
    padding: "16px 20px",
    "border-top": "1px solid var(--border-default)",
    "flex-shrink": "0",
  };

  const [closeHover, setCloseHover] = createSignal(false);

  return (
    <Show when={local.open}>
      <Portal>
        <div style={overlayStyle} onClick={handleOverlayClick} role="dialog" aria-modal="true">
          <div style={modalStyle()} onClick={(e) => e.stopPropagation()}>
            <Show when={local.title}>
              <div style={headerStyle}>
                <h2 style={titleStyle}>{local.title}</h2>
                <button
                  type="button"
                  style={{
                    ...closeButtonStyle,
                    background: closeHover() ? "var(--surface-hover)" : "transparent",
                    color: closeHover() ? "var(--text-primary)" : "var(--text-muted)",
                  }}
                  onClick={local.onClose}
                  onMouseEnter={() => setCloseHover(true)}
                  onMouseLeave={() => setCloseHover(false)}
                  aria-label="Close modal"
                >
                  <svg width="14" height="14" viewBox="0 0 14 14" fill="none">
                    <path d="M3 3L11 11M11 3L3 11" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
                  </svg>
                </button>
              </div>
            </Show>
            <div style={bodyStyle}>{local.children}</div>
            <Show when={local.footer}>
              <div style={footerStyle}>{local.footer}</div>
            </Show>
          </div>
        </div>
      </Portal>
    </Show>
  );
}
