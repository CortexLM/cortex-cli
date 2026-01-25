// Auto-generated TypeScript bindings for user input types
// Source: /root/cortex-app/crates/cli/cortex-protocol/src/user_input.rs

/** Maximum text input size in bytes - aligned with Rust cortex-protocol */
export const MAX_TEXT_SIZE = 10 * 1024 * 1024; // 10 MB

/** Maximum base64 image data size in bytes - aligned with Rust cortex-protocol */
export const MAX_IMAGE_DATA_SIZE = 20 * 1024 * 1024; // 20 MB

/** Maximum file content size in bytes - aligned with Rust cortex-protocol */
export const MAX_FILE_CONTENT_SIZE = 50 * 1024 * 1024; // 50 MB

/** Maximum URL length (2048 characters) - aligned with Rust cortex-protocol */
export const MAX_URL_LENGTH = 2048;

/** Maximum file path length (4096 characters) - aligned with Rust cortex-protocol */
export const MAX_PATH_LENGTH = 4096;

/**
 * User input types for messages.
 * These represent different kinds of content a user can send to the agent.
 * Aligned with Rust cortex-protocol UserInput enum (serde tag = "type", rename_all = "snake_case").
 */
export type UserInput =
  | { type: "text"; text: string }
  | { type: "image"; data: string; media_type: string }
  | { type: "image_url"; url: string; detail?: string | null }
  | { type: "file"; path: string; content?: string | null };

/**
 * Validation errors for user input
 */
export type UserInputValidationError =
  | { type: "text_too_long"; max_size: number; actual_size: number }
  | { type: "url_too_long"; max_length: number; actual_length: number }
  | { type: "path_too_long"; max_length: number; actual_length: number }
  | { type: "file_content_too_large"; max_size: number; actual_size: number }
  | { type: "image_data_too_large"; max_size: number; actual_size: number }
  | { type: "invalid_base64"; error: string }
  | { type: "invalid_media_type"; media_type: string };

/**
 * Helper function to create text input
 */
export function textInput(text: string): UserInput {
  return { type: "text", text };
}

/**
 * Helper function to create image URL input
 */
export function imageUrlInput(url: string): UserInput {
  return { type: "image_url", url };
}

/**
 * Helper function to create image input with base64 data
 */
export function imageInput(data: string, mediaType: string): UserInput {
  return { type: "image", data, media_type: mediaType };
}

/**
 * Helper function to create file input (path reference)
 */
export function fileInput(path: string, content?: string): UserInput {
  return { type: "file", path, content: content ?? null };
}
