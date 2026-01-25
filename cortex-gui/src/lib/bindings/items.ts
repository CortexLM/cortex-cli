// Auto-generated TypeScript bindings for turn item types
// Source: /root/cortex-app/crates/cli/cortex-protocol/src/items.rs

import type { UserInput } from "./user-input";

/**
 * Items that can occur during a turn.
 * Represents different types of content in a conversation turn.
 */
export type TurnItem =
  | ({ type: "user_message" } & UserMessageItem)
  | ({ type: "agent_message" } & AgentMessageItem)
  | ({ type: "tool_call" } & ToolCallItem)
  | ({ type: "tool_result" } & ToolResultItem)
  | ({ type: "web_search" } & WebSearchItem)
  | ({ type: "reasoning" } & ReasoningItem);

/**
 * User message item
 */
export interface UserMessageItem {
  id: string;
  parent_id?: string | null;
  content: UserInput[];
}

/**
 * Agent message item
 */
export interface AgentMessageItem {
  id: string;
  parent_id?: string | null;
  content: string;
}

/**
 * Tool call item
 */
export interface ToolCallItem {
  id: string;
  call_id: string;
  name: string;
  arguments: unknown;
}

/**
 * Tool result item
 */
export interface ToolResultItem {
  id: string;
  call_id: string;
  output: string;
  is_error: boolean;
}

/**
 * Web search item
 */
export interface WebSearchItem {
  id: string;
  query: string;
}

/**
 * Reasoning item
 */
export interface ReasoningItem {
  id: string;
  content: string;
  is_summary: boolean;
}

/**
 * Type guard for user message item
 */
export function isUserMessage(item: TurnItem): item is { type: "user_message" } & UserMessageItem {
  return item.type === "user_message";
}

/**
 * Type guard for agent message item
 */
export function isAgentMessage(
  item: TurnItem
): item is { type: "agent_message" } & AgentMessageItem {
  return item.type === "agent_message";
}

/**
 * Type guard for tool call item
 */
export function isToolCall(item: TurnItem): item is { type: "tool_call" } & ToolCallItem {
  return item.type === "tool_call";
}

/**
 * Type guard for tool result item
 */
export function isToolResult(item: TurnItem): item is { type: "tool_result" } & ToolResultItem {
  return item.type === "tool_result";
}

/**
 * Type guard for web search item
 */
export function isWebSearch(item: TurnItem): item is { type: "web_search" } & WebSearchItem {
  return item.type === "web_search";
}

/**
 * Type guard for reasoning item
 */
export function isReasoning(item: TurnItem): item is { type: "reasoning" } & ReasoningItem {
  return item.type === "reasoning";
}
