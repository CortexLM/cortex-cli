/**
 * FigmaChatPanel - Pixel-perfect chat panel matching Figma design
 * 
 * 3 States:
 * 1. Home (Full Screen) - Logo + title + prompt input
 * 2. Minimized (Overlay) - 369×297px positioned bottom-left
 * 3. Agent Working (Expanded) - Messages with progress indicators
 */

import { Component, JSX, splitProps, Show, For } from "solid-js";
import { FigmaIcon, FigmaButton, FigmaPromptInput } from "./primitives";

export type ChatPanelState = "home" | "minimized" | "expanded";

export interface ChatMessage {
  id: string;
  type: "user" | "agent";
  content: string;
  timestamp?: Date;
  actions?: ChatAction[];
  isThinking?: boolean;
  progress?: ChatProgress[];
}

export interface ChatAction {
  id: string;
  label: string;
  icon?: string;
  onClick?: () => void;
}

export interface ChatProgress {
  id: string;
  label: string;
  status: "pending" | "running" | "completed" | "error";
}

export interface FigmaChatPanelProps {
  state?: ChatPanelState;
  messages?: ChatMessage[];
  inputValue?: string;
  onInputChange?: (value: string) => void;
  onSubmit?: (value: string) => void;
  onStop?: () => void;
  isProcessing?: boolean;
  modelName?: string;
  modelIcon?: string;
  onModelClick?: () => void;
  onPlusClick?: () => void;
  onUploadClick?: () => void;
  onBuildClick?: () => void;
  onImportCodeClick?: () => void;
  onImportDesignClick?: () => void;
  class?: string;
  style?: JSX.CSSProperties;
}

// Animated Logo Component
const AnimatedLogo: Component<{ size?: number }> = (props) => {
  const size = props.size || 120;
  
  return (
    <div
      style={{
        width: `${size}px`,
        height: `${size}px`,
        position: "relative",
        display: "flex",
        "align-items": "center",
        "justify-content": "center",
      }}
    >
      {/* Glow effect */}
      <div
        style={{
          position: "absolute",
          width: "200%",
          height: "200%",
          background: "radial-gradient(circle, rgba(191,255,0,0.15) 0%, transparent 70%)",
          animation: "figma-pulse 3s ease-in-out infinite",
        }}
      />
      
      {/* Logo SVG */}
      <svg
        width={size}
        height={size}
        viewBox="0 0 120 120"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        style={{ position: "relative", "z-index": "1" }}
      >
        {/* Geometric shape matching Figma */}
        <g filter="url(#logoGlow)">
          <path
            d="M60 20L90 40L90 80L60 100L30 80L30 40L60 20Z"
            fill="#BFFF00"
          />
          <path
            d="M60 35L80 48L80 72L60 85L40 72L40 48L60 35Z"
            fill="#0D0D0D"
          />
          <path
            d="M60 48L72 56L72 68L60 76L48 68L48 56L60 48Z"
            fill="#BFFF00"
          />
        </g>
        <defs>
          <filter id="logoGlow" x="-50%" y="-50%" width="200%" height="200%">
            <feGaussianBlur stdDeviation="4" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>
      </svg>
    </div>
  );
};

export const FigmaChatPanel: Component<FigmaChatPanelProps> = (props) => {
  const [local] = splitProps(props, [
    "state",
    "messages",
    "inputValue",
    "onInputChange",
    "onSubmit",
    "onStop",
    "isProcessing",
    "modelName",
    "modelIcon",
    "onModelClick",
    "onPlusClick",
    "onUploadClick",
    "onBuildClick",
    "onImportCodeClick",
    "onImportDesignClick",
    "class",
    "style",
  ]);

  const state = () => local.state || "home";

  // Render based on state
  return (
    <Show
      when={state() === "home"}
      fallback={
        <Show
          when={state() === "minimized"}
          fallback={<ExpandedChat {...local} />}
        >
          <MinimizedChat {...local} />
        </Show>
      }
    >
      <HomeChat {...local} />
    </Show>
  );
};

/**
 * HomeChat - Full screen home state
 */
const HomeChat: Component<Omit<FigmaChatPanelProps, "state" | "messages">> = (props) => {
  const containerStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "flex-direction": "column",
    "align-items": "center",
    "justify-content": "center",
    width: "100%",
    height: "100%",
    background: "var(--figma-bg-primary, #0D0D0D)",
    gap: "32px",
    padding: "48px",
    ...props.style,
  });

  // Title: Figma node 1579:54505 - 42px Inter regular (NOT italic)
  const titleStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "42px",
    "font-weight": "400",
    "font-style": "normal", // Figma: regular, NOT italic
    color: "var(--figma-text-primary, #FFFFFF)",
    "text-align": "center",
    "line-height": "64px", // Figma: 638×64px container
  });

  const subtitleStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "16px",
    color: "var(--figma-text-muted, #808080)",
    "text-align": "center",
  });

  // Quick actions: Figma node 1579:54534 - x:1113, y:720, 347×24px
  // Positioned OUTSIDE the prompt card, aligned to the right
  const quickActionsStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "center",
    gap: "16px", // Figma: 16px gap between buttons
    "margin-top": "8px", // Small gap below prompt card
  });

  return (
    <div class={props.class} style={containerStyle()}>
      {/* Animated Logo */}
      <AnimatedLogo size={120} />

      {/* Title */}
      <h1 style={titleStyle()}>What would you like to build</h1>

      {/* Subtitle */}
      <p style={subtitleStyle()}>Start a conversation or open a project</p>

      {/* Prompt Input */}
      <FigmaPromptInput
        value={props.inputValue}
        placeholder="Send a prompt or run a command..."
        onChange={props.onInputChange}
        onSubmit={props.onSubmit}
        onStop={props.onStop}
        isProcessing={props.isProcessing}
        modelName={props.modelName}
        modelIcon={props.modelIcon}
        onModelClick={props.onModelClick}
        onPlusClick={props.onPlusClick}
        onUploadClick={props.onUploadClick}
      />

      {/* Quick Actions - Figma: Import Options Container x:1113, y:720, 347×24px */}
      <div style={quickActionsStyle()}>
        <FigmaButton variant="secondary" size="xs" icon="box" onClick={props.onBuildClick}>
          Build
        </FigmaButton>
        <FigmaButton variant="secondary" size="xs" icon="file-code" onClick={props.onImportCodeClick}>
          Import Code
        </FigmaButton>
        <FigmaButton variant="secondary" size="xs" icon="paintbrush" onClick={props.onImportDesignClick}>
          Import Design
        </FigmaButton>
      </div>
    </div>
  );
};

/**
 * MinimizedChat - Bottom-left overlay (369×297px)
 */
const MinimizedChat: Component<Omit<FigmaChatPanelProps, "state">> = (props) => {
  const containerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "8px",
    bottom: "36px", // Above status bar
    width: "369px",
    height: "297px",
    background: "var(--figma-bg-secondary, #1A1A1A)",
    "border-radius": "var(--figma-radius-lg, 12px)",
    border: "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
    display: "flex",
    "flex-direction": "column",
    padding: "12px",
    gap: "16px",
    "box-shadow": "var(--figma-elevation-3, 0 8px 16px rgba(0,0,0,0.3))",
    ...props.style,
  });

  const titleContainerStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "flex-direction": "column",
    gap: "8px",
    padding: "8px",
  });

  const titleStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "24px",
    "font-weight": "400",
    "font-style": "italic",
    color: "var(--figma-text-primary, #FFFFFF)",
    "line-height": "32px",
  });

  const subtitleStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "14px",
    color: "var(--figma-text-muted, #808080)",
    "line-height": "24px",
  });

  return (
    <div class={props.class} style={containerStyle()}>
      {/* Title Section */}
      <div style={titleContainerStyle()}>
        <h2 style={titleStyle()}>What would you like to build</h2>
        <p style={subtitleStyle()}>Start a conversation or open a project</p>
      </div>

      {/* Spacer */}
      <div style={{ flex: "1" }} />

      {/* Prompt Input */}
      <FigmaPromptInput
        value={props.inputValue}
        placeholder="Send a prompt or run a command..."
        onChange={props.onInputChange}
        onSubmit={props.onSubmit}
        onStop={props.onStop}
        isProcessing={props.isProcessing}
        modelName={props.modelName}
        modelIcon={props.modelIcon}
        onModelClick={props.onModelClick}
        onPlusClick={props.onPlusClick}
        onUploadClick={props.onUploadClick}
        style={{ width: "100%" }}
      />
    </div>
  );
};

/**
 * ExpandedChat - Chat with messages (agent working state)
 */
const ExpandedChat: Component<Omit<FigmaChatPanelProps, "state">> = (props) => {
  const containerStyle = (): JSX.CSSProperties => ({
    position: "absolute",
    left: "8px",
    bottom: "36px",
    width: "369px",
    "max-height": "calc(100vh - 120px)",
    background: "var(--figma-bg-secondary, #1A1A1A)",
    "border-radius": "var(--figma-radius-lg, 12px)",
    border: "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
    display: "flex",
    "flex-direction": "column",
    "box-shadow": "var(--figma-elevation-3, 0 8px 16px rgba(0,0,0,0.3))",
    overflow: "hidden",
    ...props.style,
  });

  const messagesContainerStyle = (): JSX.CSSProperties => ({
    flex: "1",
    "overflow-y": "auto",
    padding: "12px",
    display: "flex",
    "flex-direction": "column",
    gap: "16px",
  });

  const inputContainerStyle = (): JSX.CSSProperties => ({
    padding: "12px",
    "border-top": "1px solid var(--figma-border-default, rgba(255,255,255,0.1))",
  });

  return (
    <div class={props.class} style={containerStyle()}>
      {/* Messages */}
      <div style={messagesContainerStyle()}>
        <For each={props.messages || []}>
          {(message) => <ChatMessageBubble message={message} />}
        </For>
      </div>

      {/* Input */}
      <div style={inputContainerStyle()}>
        <FigmaPromptInput
          value={props.inputValue}
          placeholder="Send a prompt or run a command..."
          onChange={props.onInputChange}
          onSubmit={props.onSubmit}
          onStop={props.onStop}
          isProcessing={props.isProcessing}
          modelName={props.modelName}
          modelIcon={props.modelIcon}
          onModelClick={props.onModelClick}
          onPlusClick={props.onPlusClick}
          onUploadClick={props.onUploadClick}
          style={{ width: "100%" }}
        />
      </div>
    </div>
  );
};

/**
 * ChatMessageBubble - Individual message display
 */
interface ChatMessageBubbleProps {
  message: ChatMessage;
}

const ChatMessageBubble: Component<ChatMessageBubbleProps> = (props) => {
  const isUser = () => props.message.type === "user";

  const containerStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "flex-direction": "column",
    gap: "8px",
    padding: "12px",
    background: isUser()
      ? "var(--figma-bg-tertiary, #262626)"
      : "transparent",
    "border-radius": "var(--figma-radius-md, 8px)",
  });

  const contentStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "14px",
    color: "var(--figma-text-primary, #FFFFFF)",
    "line-height": "1.5",
    "white-space": "pre-wrap",
  });

  const thinkingStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "flex-start",
    gap: "8px",
    color: "var(--figma-text-muted, #808080)",
    "font-size": "14px",
  });

  const actionsStyle = (): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "center",
    gap: "16px",
    "margin-top": "8px",
  });

  const actionLinkStyle = (): JSX.CSSProperties => ({
    "font-family": "var(--figma-font-sans, Inter, sans-serif)",
    "font-size": "12px",
    color: "var(--figma-accent-primary, #BFFF00)",
    cursor: "pointer",
    display: "flex",
    "align-items": "center",
    gap: "4px",
    background: "transparent",
    border: "none",
    padding: "0",
  });

  const progressItemStyle = (status: string): JSX.CSSProperties => ({
    display: "flex",
    "align-items": "center",
    gap: "8px",
    "font-size": "12px",
    color: status === "completed"
      ? "var(--figma-success, #10B981)"
      : status === "error"
      ? "var(--figma-error, #EF4444)"
      : "var(--figma-text-muted, #808080)",
  });

  return (
    <div style={containerStyle()}>
      {/* Thinking indicator */}
      <Show when={props.message.isThinking}>
        <div style={thinkingStyle()}>
          <FigmaIcon name="star" size={16} color="var(--figma-accent-primary, #BFFF00)" />
          <span>Thinking...</span>
        </div>
      </Show>

      {/* Content */}
      <p style={contentStyle()}>{props.message.content}</p>

      {/* Progress items */}
      <Show when={props.message.progress && props.message.progress.length > 0}>
        <div style={{ display: "flex", "flex-direction": "column", gap: "4px" }}>
          <For each={props.message.progress}>
            {(item) => (
              <div style={progressItemStyle(item.status)}>
                <FigmaIcon
                  name={item.status === "completed" ? "check" : item.status === "error" ? "alert" : "star"}
                  size={14}
                />
                <span>{item.label}</span>
              </div>
            )}
          </For>
        </div>
      </Show>

      {/* Actions */}
      <Show when={props.message.actions && props.message.actions.length > 0}>
        <div style={actionsStyle()}>
          <For each={props.message.actions}>
            {(action) => (
              <button style={actionLinkStyle()} onClick={action.onClick}>
                <Show when={action.icon}>
                  <FigmaIcon name={action.icon!} size={12} />
                </Show>
                {action.label}
              </button>
            )}
          </For>
        </div>
      </Show>
    </div>
  );
};

export default FigmaChatPanel;
