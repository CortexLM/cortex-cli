import { createHighlighter, type Highlighter } from "shiki";

let highlighter: Highlighter | null = null;

interface HighlightRequest {
  code: string;
  lang: string;
  id: string;
}

interface HighlightResponse {
  id: string;
  html: string | null;
  error: string | null;
}

/**
 * Initialize or retrieve the shared highlighter instance
 */
async function getHighlighter(): Promise<Highlighter> {
  if (!highlighter) {
    highlighter = await createHighlighter({
      themes: ["github-dark"],
      langs: ["typescript", "javascript", "rust", "python", "bash", "json"],
    });
  }
  return highlighter;
}

/**
 * Handle incoming highlight requests from the main thread
 */
self.onmessage = async (event: MessageEvent<HighlightRequest>) => {
  const { code, lang, id } = event.data;

  try {
    const hl = await getHighlighter();
    const html = hl.codeToHtml(code, { lang, theme: "github-dark" });
    const response: HighlightResponse = { id, html, error: null };
    self.postMessage(response);
  } catch (error) {
    const errorMessage = error instanceof Error ? error.message : String(error);
    const response: HighlightResponse = { id, html: null, error: errorMessage };
    self.postMessage(response);
  }
};
