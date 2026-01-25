// Auto-generated TypeScript bindings for model response types
// Source: /root/cortex-app/crates/cli/cortex-protocol/src/models.rs

/**
 * Items that can appear in a model response.
 */
export type ResponseItem =
  | {
      type: "message";
      id?: string | null;
      parent_id?: string | null;
      role: string;
      content: ContentItem[];
    }
  | {
      type: "function_call";
      id: string;
      call_id: string;
      name: string;
      arguments: string;
    }
  | {
      type: "function_call_output";
      id: string;
      call_id: string;
      output: string;
    }
  | {
      type: "reasoning";
      id?: string | null;
      content: ReasoningContent[];
    }
  | {
      type: "file_citation";
      file_id: string;
      quote?: string | null;
    }
  | {
      type: "web_search_result";
      id: string;
      url: string;
      title: string;
      snippet?: string | null;
    };

/**
 * Content items within a message.
 */
export type ContentItem =
  | { type: "input_text"; text: string }
  | { type: "output_text"; text: string }
  | { type: "input_image"; image_url: string; detail?: string | null }
  | {
      type: "input_image_base64";
      data: string;
      media_type: string;
      detail?: string | null;
    }
  | { type: "refusal"; refusal: string }
  | { type: "tool_use"; id: string; name: string; input: unknown }
  | {
      type: "tool_result";
      tool_use_id: string;
      content: string;
      is_error: boolean;
    };

/**
 * Reasoning content from the model.
 */
export type ReasoningContent =
  | { type: "summary"; text: string }
  | { type: "thinking"; text: string };

/**
 * Local shell action for tool calls.
 */
export type LocalShellAction =
  | ({ type: "exec" } & LocalShellExecAction)
  | { type: "read_file"; path: string }
  | { type: "write_file"; path: string; content: string }
  | { type: "list_dir"; path: string };

/**
 * Shell execution action.
 */
export interface LocalShellExecAction {
  command: string[];
  workdir?: string | null;
  timeout_ms?: number | null;
}

/**
 * Status of a local shell operation.
 */
export type LocalShellStatus =
  | {
      type: "success";
      exit_code: number;
      stdout: string;
      stderr: string;
    }
  | {
      type: "error";
      message: string;
      exit_code?: number | null;
    }
  | { type: "timeout"; stdout: string; stderr: string }
  | { type: "pending_approval" }
  | { type: "denied" };

/**
 * Type guard for message response item
 */
export function isMessageItem(item: ResponseItem): item is ResponseItem & { type: "message" } {
  return item.type === "message";
}

/**
 * Type guard for function call response item
 */
export function isFunctionCallItem(
  item: ResponseItem
): item is ResponseItem & { type: "function_call" } {
  return item.type === "function_call";
}

/**
 * Type guard for reasoning response item
 */
export function isReasoningItem(item: ResponseItem): item is ResponseItem & { type: "reasoning" } {
  return item.type === "reasoning";
}

/**
 * Extract text content from a message response item
 */
export function getTextContent(item: ResponseItem): string | null {
  if (item.type !== "message") {
    return null;
  }
  const texts = item.content
    .filter(
      (c): c is { type: "input_text" | "output_text"; text: string } =>
        c.type === "input_text" || c.type === "output_text"
    )
    .map((c) => c.text);
  return texts.length > 0 ? texts.join("") : null;
}
