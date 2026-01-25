/**
 * MonacoDiffViewer component
 *
 * Monaco Editor-based side-by-side diff viewer for comparing code changes.
 * Features a dark theme matching the Cortex application design.
 */

import { onMount, onCleanup, createEffect, type Component } from "solid-js";
import type * as Monaco from "monaco-editor";
import loader from "@monaco-editor/loader";

/**
 * Log levels for component logging
 */
const LOG_PREFIX = "[MonacoDiffViewer]";

/**
 * Monaco theme configuration matching Cortex dark theme
 */
const CORTEX_DARK_THEME: Monaco.editor.IStandaloneThemeData = {
  base: "vs-dark",
  inherit: true,
  rules: [],
  colors: {
    "editor.background": "#0a0a0a",
    "editor.foreground": "#fafafa",
    "editorLineNumber.foreground": "#525252",
    "editor.selectionBackground": "#3b82f644",
    "editor.lineHighlightBackground": "#1a1a1a",
    "editorCursor.foreground": "#fafafa",
    "editorWhitespace.foreground": "#404040",
    "diffEditor.insertedTextBackground": "#22c55e22",
    "diffEditor.removedTextBackground": "#ef444422",
    "diffEditor.insertedLineBackground": "#22c55e15",
    "diffEditor.removedLineBackground": "#ef444415",
  },
};

/**
 * Theme name constant
 */
const THEME_NAME = "cortex-dark";

/**
 * Default editor configuration
 */
const DEFAULT_FONT_FAMILY = '"JetBrains Mono", "Fira Code", monospace';
const DEFAULT_FONT_SIZE = 13;
const DEFAULT_LINE_HEIGHT = 20;
const DEFAULT_HEIGHT = "400px";

/**
 * Props for the MonacoDiffViewer component
 */
interface MonacoDiffViewerProps {
  /** Original content (left side) */
  original: string;
  /** Modified content (right side) */
  modified: string;
  /** Programming language for syntax highlighting */
  language?: string;
  /** Whether the editor is read-only */
  readonly?: boolean;
  /** Custom height for the editor container */
  height?: string;
}

/**
 * MonacoDiffViewer renders a Monaco Editor diff view comparing original and modified content.
 * Supports syntax highlighting, dark theme, and responsive layout.
 */
export const MonacoDiffViewer: Component<MonacoDiffViewerProps> = (props) => {
  let containerRef: HTMLDivElement | undefined;
  let editorInstance: Monaco.editor.IStandaloneDiffEditor | null = null;
  let originalModel: Monaco.editor.ITextModel | null = null;
  let modifiedModel: Monaco.editor.ITextModel | null = null;
  let monacoRef: typeof Monaco | null = null;

  /**
   * Initializes the Monaco diff editor with proper configuration
   */
  const initializeEditor = async (): Promise<void> => {
    if (!containerRef) {
      console.warn(LOG_PREFIX, "Container ref not available during initialization");
      return;
    }

    try {
      const monacoInstance = await loader.init();
      monacoRef = monacoInstance;

      monacoInstance.editor.defineTheme(THEME_NAME, CORTEX_DARK_THEME);
      monacoInstance.editor.setTheme(THEME_NAME);

      const language = props.language ?? "text";

      originalModel = monacoInstance.editor.createModel(props.original, language);
      modifiedModel = monacoInstance.editor.createModel(props.modified, language);

      const diffEditor = monacoInstance.editor.createDiffEditor(containerRef, {
        automaticLayout: true,
        readOnly: props.readonly ?? true,
        renderSideBySide: true,
        ignoreTrimWhitespace: false,
        renderIndicators: true,
        originalEditable: false,
        fontFamily: DEFAULT_FONT_FAMILY,
        fontSize: DEFAULT_FONT_SIZE,
        lineHeight: DEFAULT_LINE_HEIGHT,
        minimap: { enabled: false },
        scrollBeyondLastLine: false,
        wordWrap: "on",
        diffWordWrap: "on",
        scrollbar: {
          vertical: "auto",
          horizontal: "auto",
          verticalScrollbarSize: 8,
          horizontalScrollbarSize: 8,
        },
      });

      editorInstance = diffEditor;

      if (originalModel && modifiedModel) {
        diffEditor.setModel({
          original: originalModel,
          modified: modifiedModel,
        });
      }

      console.info(LOG_PREFIX, "Editor initialized successfully", {
        language,
        originalLength: props.original.length,
        modifiedLength: props.modified.length,
      });
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      console.error(LOG_PREFIX, "Failed to initialize Monaco editor", {
        error: errorMessage,
        stack: error instanceof Error ? error.stack : undefined,
      });
    }
  };

  /**
   * Cleans up Monaco editor resources
   */
  const cleanupEditor = (): void => {
    try {
      originalModel?.dispose();
      modifiedModel?.dispose();
      editorInstance?.dispose();

      originalModel = null;
      modifiedModel = null;
      editorInstance = null;
      monacoRef = null;

      console.info(LOG_PREFIX, "Editor resources cleaned up");
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      console.error(LOG_PREFIX, "Error during cleanup", { error: errorMessage });
    }
  };

  onMount(() => {
    void initializeEditor();
  });

  onCleanup(cleanupEditor);

  createEffect(() => {
    const original = props.original;
    const modified = props.modified;

    const currentOriginalModel = originalModel;
    const currentModifiedModel = modifiedModel;

    if (currentOriginalModel && currentModifiedModel) {
      currentOriginalModel.setValue(original);
      currentModifiedModel.setValue(modified);
    }
  });

  createEffect(() => {
    const language = props.language;
    const currentMonaco = monacoRef;
    const currentOriginalModel = originalModel;
    const currentModifiedModel = modifiedModel;

    if (currentMonaco && currentOriginalModel && currentModifiedModel && language) {
      currentMonaco.editor.setModelLanguage(currentOriginalModel, language);
      currentMonaco.editor.setModelLanguage(currentModifiedModel, language);
    }
  });

  return (
    <div
      ref={containerRef}
      class="w-full overflow-hidden rounded-lg border border-border"
      style={{ height: props.height ?? DEFAULT_HEIGHT }}
      role="region"
      aria-label="Code diff viewer"
    />
  );
};
