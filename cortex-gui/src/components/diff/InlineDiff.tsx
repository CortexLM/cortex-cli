/**
 * InlineDiff component
 *
 * Lightweight inline diff display for small code changes.
 * Uses a simple line-by-line comparison algorithm without Monaco Editor.
 */

import { For, type Component, createMemo } from "solid-js";

/**
 * Log prefix for component logging
 */
const LOG_PREFIX = "[InlineDiff]";

/**
 * Line types for diff display
 */
type DiffLineType = "add" | "remove" | "same";

/**
 * Represents a single line in the diff output
 */
interface DiffLine {
  /** Type of change for this line */
  type: DiffLineType;
  /** Content of the line */
  content: string;
  /** Original line number (if applicable) */
  originalLineNumber?: number;
  /** Modified line number (if applicable) */
  modifiedLineNumber?: number;
}

/**
 * CSS classes for diff line types
 */
const LINE_CLASSES: Record<DiffLineType, string> = {
  add: "bg-green-500/20 text-green-400",
  remove: "bg-red-500/20 text-red-400",
  same: "text-muted-foreground",
} as const;

/**
 * Prefix characters for diff line types
 */
const LINE_PREFIXES: Record<DiffLineType, string> = {
  add: "+",
  remove: "-",
  same: " ",
} as const;

/**
 * Default maximum lines to display
 */
const DEFAULT_MAX_LINES = 100;

/**
 * Props for the InlineDiff component
 */
interface InlineDiffProps {
  /** Original content to compare */
  original: string;
  /** Modified content to compare */
  modified: string;
  /** Maximum number of lines to display */
  maxLines?: number;
}

/**
 * Computes a simple line-by-line diff between original and modified content.
 * Uses a basic comparison algorithm optimized for readability.
 *
 * @param original - Original content string
 * @param modified - Modified content string
 * @returns Array of diff lines with type annotations
 */
function computeLineDiff(original: string, modified: string): DiffLine[] {
  const origLines = original.split("\n");
  const modLines = modified.split("\n");
  const result: DiffLine[] = [];

  let origIndex = 0;
  let modIndex = 0;
  let origLineNum = 1;
  let modLineNum = 1;

  while (origIndex < origLines.length || modIndex < modLines.length) {
    if (origIndex >= origLines.length) {
      result.push({
        type: "add",
        content: modLines[modIndex],
        modifiedLineNumber: modLineNum,
      });
      modIndex++;
      modLineNum++;
    } else if (modIndex >= modLines.length) {
      result.push({
        type: "remove",
        content: origLines[origIndex],
        originalLineNumber: origLineNum,
      });
      origIndex++;
      origLineNum++;
    } else if (origLines[origIndex] === modLines[modIndex]) {
      result.push({
        type: "same",
        content: origLines[origIndex],
        originalLineNumber: origLineNum,
        modifiedLineNumber: modLineNum,
      });
      origIndex++;
      modIndex++;
      origLineNum++;
      modLineNum++;
    } else {
      const lookAheadLimit = Math.min(
        10,
        Math.max(origLines.length - origIndex, modLines.length - modIndex)
      );

      let foundMatch = false;
      for (let lookAhead = 1; lookAhead <= lookAheadLimit && !foundMatch; lookAhead++) {
        if (
          modIndex + lookAhead < modLines.length &&
          origLines[origIndex] === modLines[modIndex + lookAhead]
        ) {
          for (let addIdx = 0; addIdx < lookAhead; addIdx++) {
            result.push({
              type: "add",
              content: modLines[modIndex + addIdx],
              modifiedLineNumber: modLineNum + addIdx,
            });
          }
          modIndex += lookAhead;
          modLineNum += lookAhead;
          foundMatch = true;
        } else if (
          origIndex + lookAhead < origLines.length &&
          origLines[origIndex + lookAhead] === modLines[modIndex]
        ) {
          for (let remIdx = 0; remIdx < lookAhead; remIdx++) {
            result.push({
              type: "remove",
              content: origLines[origIndex + remIdx],
              originalLineNumber: origLineNum + remIdx,
            });
          }
          origIndex += lookAhead;
          origLineNum += lookAhead;
          foundMatch = true;
        }
      }

      if (!foundMatch) {
        result.push({
          type: "remove",
          content: origLines[origIndex],
          originalLineNumber: origLineNum,
        });
        result.push({
          type: "add",
          content: modLines[modIndex],
          modifiedLineNumber: modLineNum,
        });
        origIndex++;
        modIndex++;
        origLineNum++;
        modLineNum++;
      }
    }
  }

  return result;
}

/**
 * InlineDiff renders a lightweight inline diff view comparing original and modified content.
 * Best suited for small diffs displayed within chat messages or notifications.
 */
export const InlineDiff: Component<InlineDiffProps> = (props) => {
  const diffLines = createMemo(() => {
    const startTime = performance.now();
    const lines = computeLineDiff(props.original, props.modified);
    const duration = performance.now() - startTime;

    if (duration > 50) {
      console.info(LOG_PREFIX, "Diff computation completed", {
        originalLines: props.original.split("\n").length,
        modifiedLines: props.modified.split("\n").length,
        resultLines: lines.length,
        durationMs: duration.toFixed(2),
      });
    }

    const maxLines = props.maxLines ?? DEFAULT_MAX_LINES;
    return lines.slice(0, maxLines);
  });

  const isTruncated = createMemo(() => {
    const allLines = computeLineDiff(props.original, props.modified);
    const maxLines = props.maxLines ?? DEFAULT_MAX_LINES;
    return allLines.length > maxLines;
  });

  return (
    <pre
      class="rounded-lg bg-muted/50 p-3 text-sm font-mono overflow-x-auto"
      role="region"
      aria-label="Inline code diff"
    >
      <For each={diffLines()}>
        {(line) => (
          <div class={LINE_CLASSES[line.type]}>
            <span class="select-none mr-2 opacity-70" aria-hidden="true">
              {LINE_PREFIXES[line.type]}
            </span>
            <span>{line.content || " "}</span>
          </div>
        )}
      </For>
      {isTruncated() && (
        <div class="mt-2 text-center text-muted-foreground text-xs">
          ... diff truncated (showing first {props.maxLines ?? DEFAULT_MAX_LINES} lines)
        </div>
      )}
    </pre>
  );
};
