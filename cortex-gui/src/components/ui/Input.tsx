import { JSX, splitProps, Show, createSignal } from "solid-js";

export interface InputProps extends Omit<JSX.InputHTMLAttributes<HTMLInputElement>, "style"> {
  label?: string;
  error?: string;
  hint?: string;
  icon?: JSX.Element;
  iconRight?: JSX.Element;
  style?: JSX.CSSProperties;
}

export function Input(props: InputProps) {
  const [local, rest] = splitProps(props, [
    "label",
    "error",
    "hint",
    "icon",
    "iconRight",
    "style",
    "onFocus",
    "onBlur",
  ]);

  const [isFocused, setIsFocused] = createSignal(false);

  const containerStyle: JSX.CSSProperties = {
    display: "flex",
    "flex-direction": "column",
    gap: "4px",
  };

  const labelStyle: JSX.CSSProperties = {
    "font-size": "13px",
    "font-weight": "600",
    color: "var(--text-primary)",
    "margin-bottom": "6px",
  };

  const wrapperStyle = (): JSX.CSSProperties => ({
    position: "relative",
    display: "flex",
    "align-items": "center",
  });

  const inputStyle = (): JSX.CSSProperties => ({
    width: "100%",
    height: "32px",
    padding: local.icon ? "8px 12px 8px 36px" : local.iconRight ? "8px 36px 8px 12px" : "8px 12px",
    background: "var(--surface-input)",
    border: local.error 
      ? "1px solid var(--state-error)" 
      : isFocused() 
        ? "2px solid var(--border-focus)"
        : "1px solid var(--border-default)",
    "border-radius": "6px",
    color: "var(--text-primary)",
    "font-family": "var(--jb-font-ui)",
    "font-size": "13px",
    outline: "none",
    transition: "border-color 150ms ease, background 150ms ease",
    ...local.style,
  });

  const iconStyle: JSX.CSSProperties = {
    position: "absolute",
    left: "12px",
    width: "var(--jb-icon-size)",
    height: "var(--jb-icon-size)",
    color: "var(--text-muted)",
    "pointer-events": "none",
  };

  const iconRightStyle: JSX.CSSProperties = {
    position: "absolute",
    right: "12px",
    width: "var(--jb-icon-size)",
    height: "var(--jb-icon-size)",
    color: "var(--text-muted)",
    "pointer-events": "none",
  };

  const hintStyle: JSX.CSSProperties = {
    "font-size": "12px",
    color: local.error ? "var(--state-error)" : "var(--text-muted)",
    "margin-top": "4px",
  };

  const handleMouseEnter = (e: MouseEvent) => {
    if (!isFocused()) {
      (e.currentTarget as HTMLElement).style.borderColor = "var(--border-hover)";
    }
  };

  const handleMouseLeave = (e: MouseEvent) => {
    if (!isFocused()) {
      (e.currentTarget as HTMLElement).style.borderColor = "var(--border-default)";
    }
  };

  const handleFocus: JSX.FocusEventHandler<HTMLInputElement, FocusEvent> = (e) => {
    setIsFocused(true);
    if (typeof local.onFocus === "function") {
      local.onFocus(e);
    }
  };

  const handleBlur: JSX.FocusEventHandler<HTMLInputElement, FocusEvent> = (e) => {
    setIsFocused(false);
    if (typeof local.onBlur === "function") {
      local.onBlur(e);
    }
  };

  return (
    <div style={containerStyle}>
      <Show when={local.label}>
        <label style={labelStyle}>{local.label}</label>
      </Show>
      <div style={wrapperStyle()}>
        <Show when={local.icon}>
          <span style={iconStyle}>{local.icon}</span>
        </Show>
        <input
          {...rest}
          style={inputStyle()}
          onFocus={handleFocus}
          onBlur={handleBlur}
          onMouseEnter={handleMouseEnter}
          onMouseLeave={handleMouseLeave}
        />
        <Show when={local.iconRight}>
          <span style={iconRightStyle}>{local.iconRight}</span>
        </Show>
      </div>
      <Show when={local.error || local.hint}>
        <span style={hintStyle}>{local.error || local.hint}</span>
      </Show>
    </div>
  );
}

export interface TextareaProps extends Omit<JSX.TextareaHTMLAttributes<HTMLTextAreaElement>, "style"> {
  label?: string;
  error?: string;
  hint?: string;
  style?: JSX.CSSProperties;
}

export function Textarea(props: TextareaProps) {
  const [local, rest] = splitProps(props, ["label", "error", "hint", "style", "onFocus", "onBlur"]);
  const [isFocused, setIsFocused] = createSignal(false);

  const containerStyle: JSX.CSSProperties = {
    display: "flex",
    "flex-direction": "column",
    gap: "4px",
  };

  const labelStyle: JSX.CSSProperties = {
    "font-size": "13px",
    "font-weight": "600",
    color: "var(--text-primary)",
    "margin-bottom": "6px",
  };

  const [isHovered, setIsHovered] = createSignal(false);

  const textareaStyle = (): JSX.CSSProperties => ({
    width: "100%",
    padding: "8px 12px",
    background: "var(--surface-input)",
    border: local.error 
      ? "1px solid var(--state-error)" 
      : isFocused() 
        ? "2px solid var(--border-focus)"
        : isHovered()
          ? "1px solid var(--border-hover)"
          : "1px solid var(--border-default)",
    "border-radius": "6px",
    color: "var(--text-primary)",
    "font-family": "var(--jb-font-ui)",
    "font-size": "13px",
    outline: "none",
    resize: "vertical",
    "min-height": "80px",
    transition: "border-color 150ms ease, background 150ms ease",
    ...local.style,
  });

  const hintStyle: JSX.CSSProperties = {
    "font-size": "12px",
    color: local.error ? "var(--state-error)" : "var(--text-muted)",
    "margin-top": "4px",
  };

  return (
    <div style={containerStyle}>
      <Show when={local.label}>
        <label style={labelStyle}>{local.label}</label>
      </Show>
      <textarea
        {...rest}
        style={textareaStyle()}
        onFocus={(e) => { setIsFocused(true); if (typeof local.onFocus === "function") local.onFocus(e); }}
        onBlur={(e) => { setIsFocused(false); if (typeof local.onBlur === "function") local.onBlur(e); }}
        onMouseEnter={() => setIsHovered(true)}
        onMouseLeave={() => setIsHovered(false)}
      />
      <Show when={local.error || local.hint}>
        <span style={hintStyle}>{local.error || local.hint}</span>
      </Show>
    </div>
  );
}
