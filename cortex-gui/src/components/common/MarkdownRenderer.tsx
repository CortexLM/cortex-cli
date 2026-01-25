import { createResource, createMemo, Suspense, Show, type Component } from "solid-js";
import { unified } from "unified";
import remarkParse from "remark-parse";
import remarkGfm from "remark-gfm";
import remarkRehype from "remark-rehype";
import rehypeStringify from "rehype-stringify";

/**
 * Processes markdown content to HTML using unified/remark pipeline.
 * Supports GitHub Flavored Markdown (tables, checkboxes, strikethrough, etc.)
 */
async function renderMarkdown(content: string): Promise<string> {
  const processor = unified()
    .use(remarkParse)
    .use(remarkGfm)
    .use(remarkRehype, { allowDangerousHtml: true })
    .use(rehypeStringify, { allowDangerousHtml: true });

  const result = await processor.process(content);
  return String(result);
}

/**
 * Props for the MarkdownRenderer component
 */
interface MarkdownRendererProps {
  /** The markdown content to render */
  content: string;
  /** Optional additional CSS classes */
  class?: string;
}

/**
 * MarkdownRenderer converts markdown content to styled HTML.
 *
 * Features:
 * - Full GitHub Flavored Markdown support (GFM)
 * - Tables, checkboxes, strikethrough, autolinks
 * - Async rendering with loading state
 * - Prose styling for readable typography
 *
 * Note: For code blocks with syntax highlighting, use CodeBlock component
 * directly or implement a custom rehype plugin to extract code blocks.
 */
export const MarkdownRenderer: Component<MarkdownRendererProps> = (props) => {
  // Memoize content to prevent unnecessary re-renders
  const content = createMemo(() => props.content);

  const [html] = createResource(content, renderMarkdown);

  return (
    <Suspense
      fallback={
        <div
          class="animate-pulse text-muted-foreground"
          role="status"
          aria-label="Loading markdown"
        >
          Rendering...
        </div>
      }
    >
      <Show when={html()}>
        <div
          class={`prose prose-invert max-w-none ${props.class ?? ""}`}
          // eslint-disable-next-line solid/no-innerhtml -- Markdown HTML output is rendered intentionally
          innerHTML={html()}
        />
      </Show>
    </Suspense>
  );
};
