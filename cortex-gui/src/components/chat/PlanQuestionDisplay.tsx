import { Component, For, Show, createSignal } from "solid-js";

interface PlanQuestion {
  id: string;
  question: string;
  suggestions: string[];
  required: boolean;
}

interface PlanQuestionDisplayProps {
  question: PlanQuestion;
  onAnswer: (questionId: string, answer: string) => void;
}

export const PlanQuestionDisplay: Component<PlanQuestionDisplayProps> = (props) => {
  const [customAnswer, setCustomAnswer] = createSignal("");
  const [isSubmitting, setIsSubmitting] = createSignal(false);

  const handleSuggestionClick = (suggestion: string) => {
    setIsSubmitting(true);
    props.onAnswer(props.question.id, suggestion);
  };

  const handleCustomSubmit = () => {
    const answer = customAnswer().trim();
    if (!answer) return;
    setIsSubmitting(true);
    props.onAnswer(props.question.id, answer);
  };

  return (
    <div class="plan-question p-4 rounded-lg bg-primary/10 border border-primary/30 my-4">
      <div class="flex items-start gap-3">
        <div class="p-2 rounded-full bg-primary/20">
          <svg class="w-4 h-4 text-primary" fill="none" stroke="currentColor" viewBox="0 0 24 24">
            <path
              stroke-linecap="round"
              stroke-linejoin="round"
              stroke-width="2"
              d="M8.228 9c.549-1.165 2.03-2 3.772-2 2.21 0 4 1.343 4 3 0 1.4-1.278 2.575-3.006 2.907-.542.104-.994.54-.994 1.093m0 3h.01M21 12a9 9 0 11-18 0 9 9 0 0118 0z"
            />
          </svg>
        </div>
        <div class="flex-1">
          <p class="text-sm text-foreground mb-3">
            {props.question.question}
            <Show when={props.question.required}>
              <span class="text-destructive ml-1">*</span>
            </Show>
          </p>

          <Show when={props.question.suggestions.length > 0}>
            <div class="flex flex-wrap gap-2 mb-3">
              <For each={props.question.suggestions}>
                {(suggestion) => (
                  <button
                    class="px-3 py-1.5 text-xs rounded-full bg-primary/20 text-primary-foreground hover:bg-primary/30 transition-colors duration-150 disabled:opacity-50"
                    onClick={() => handleSuggestionClick(suggestion)}
                    disabled={isSubmitting()}
                  >
                    {suggestion}
                  </button>
                )}
              </For>
            </div>
          </Show>

          <div class="flex gap-2">
            <input
              type="text"
              value={customAnswer()}
              onInput={(e) => setCustomAnswer(e.currentTarget.value)}
              onKeyPress={(e) => e.key === "Enter" && handleCustomSubmit()}
              placeholder="Type your answer..."
              class="flex-1 px-3 py-1.5 text-sm rounded bg-background border border-border text-foreground placeholder:text-muted-foreground focus:border-primary focus:outline-none transition-colors duration-150"
              disabled={isSubmitting()}
            />
            <button
              onClick={handleCustomSubmit}
              disabled={!customAnswer().trim() || isSubmitting()}
              class="px-3 py-1.5 text-sm rounded bg-primary text-primary-foreground hover:bg-primary/90 disabled:opacity-50 disabled:cursor-not-allowed transition-colors duration-150"
            >
              Answer
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
