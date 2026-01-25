import { createResource, Show, createSignal, type Component } from "solid-js";
import { createHighlighter, type Highlighter } from "shiki";

/**
 * Singleton highlighter instance for efficient reuse across components.
 * Initialized lazily on first use.
 */
let highlighterPromise: Promise<Highlighter> | null = null;

/**
 * Retrieves or creates the singleton Shiki highlighter with common language support.
 * Uses lazy initialization to avoid blocking initial render.
 */
async function getHighlighter(): Promise<Highlighter> {
  if (!highlighterPromise) {
    highlighterPromise = createHighlighter({
      themes: ["github-dark", "github-light"],
      langs: [
        "typescript",
        "javascript",
        "tsx",
        "jsx",
        "rust",
        "python",
        "go",
        "java",
        "bash",
        "shell",
        "zsh",
        "json",
        "yaml",
        "toml",
        "xml",
        "markdown",
        "html",
        "css",
        "scss",
        "sql",
        "graphql",
        "dockerfile",
        "diff",
      ],
    });
  }
  return highlighterPromise;
}

/**
 * Escapes HTML special characters to prevent XSS in fallback rendering.
 */
function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#039;");
}

/**
 * Props for the CodeBlock component
 */
interface CodeBlockProps {
  /** The source code to display */
  code: string;
  /** The programming language for syntax highlighting */
  language?: string;
  /** Whether to show line numbers (reserved for future use) */
  showLineNumbers?: boolean;
  /** Maximum height of the code container with overflow scroll */
  maxHeight?: string;
}

/**
 * CodeBlock renders syntax-highlighted code using Shiki (VS Code's highlighting engine).
 *
 * Features:
 * - Async Shiki loading with singleton pattern for efficiency
 * - Copy to clipboard functionality with visual feedback
 * - Graceful fallback for unknown languages
 * - Configurable max height with scroll overflow
 * - Responsive language badge and copy button
 */
export const CodeBlock: Component<CodeBlockProps> = (props) => {
  const [copied, setCopied] = createSignal(false);

  const [highlighted] = createResource(
    () => ({ code: props.code, lang: props.language ?? "text" }),
    async ({ code, lang }) => {
      const highlighter = await getHighlighter();
      const supportedLangs = highlighter.getLoadedLanguages();

      if (supportedLangs.includes(lang)) {
        return highlighter.codeToHtml(code, {
          lang,
          theme: "github-dark",
        });
      }

      // Fallback for unknown languages - render as plain text with HTML escaping
      return `<pre class="shiki github-dark"><code>${escapeHtml(code)}</code></pre>`;
    }
  );

  const copyToClipboard = async () => {
    await navigator.clipboard.writeText(props.code);
    setCopied(true);
    const timeoutId = window.setTimeout(() => setCopied(false), 2000);
    // Cleanup handled by component lifecycle in SolidJS
    return () => window.clearTimeout(timeoutId);
  };

  return (
    <div class="group relative overflow-hidden rounded-lg border border-border">
      {/* Header with language label and copy button */}
      <div class="flex items-center justify-between bg-muted/50 px-4 py-2 text-xs">
        <span class="text-muted-foreground">{props.language ?? "text"}</span>
        <button
          type="button"
          onClick={copyToClipboard}
          class="text-muted-foreground opacity-0 transition-opacity hover:text-foreground group-hover:opacity-100"
          aria-label={copied() ? "Copied to clipboard" : "Copy code to clipboard"}
        >
          {copied() ? "✓ Copied" : "Copy"}
        </button>
      </div>

      {/* Code content with syntax highlighting */}
      <div class="overflow-auto" style={{ "max-height": props.maxHeight ?? "400px" }}>
        <Show
          when={highlighted()}
          fallback={
            <pre class="bg-[#0d1117] p-4">
              <code class="text-sm">{props.code}</code>
            </pre>
          }
        >
          <div
            class="[&_code]:text-sm [&_pre]:m-0 [&_pre]:bg-[#0d1117] [&_pre]:p-4"
            // eslint-disable-next-line solid/no-innerhtml -- Shiki output is sanitized syntax-highlighted HTML
            innerHTML={highlighted()}
          />
        </Show>
      </div>
    </div>
  );
};
