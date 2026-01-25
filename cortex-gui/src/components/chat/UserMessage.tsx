import type { Component } from "solid-js";

/**
 * Props for the UserMessage component
 */
interface UserMessageProps {
  /** The message content text */
  content: string;
  /** Optional timestamp for the message */
  timestamp?: Date;
}

/**
 * UserMessage renders a user's chat message in a styled bubble.
 * Messages are aligned to the right side to distinguish from assistant messages.
 */
export const UserMessage: Component<UserMessageProps> = (props) => {
  const formattedTime = () => {
    if (!props.timestamp) return null;
    return props.timestamp.toLocaleTimeString(undefined, {
      hour: "2-digit",
      minute: "2-digit",
    });
  };

  return (
    <div class="flex justify-end px-4 py-2">
      <div
        class="max-w-[80%] rounded-lg bg-primary px-4 py-2 text-primary-foreground shadow-sm"
        role="article"
        aria-label="User message"
      >
        <p class="whitespace-pre-wrap break-words">{props.content}</p>
        {props.timestamp && (
          <span class="mt-1 block text-right text-xs opacity-70">{formattedTime()}</span>
        )}
      </div>
    </div>
  );
};
