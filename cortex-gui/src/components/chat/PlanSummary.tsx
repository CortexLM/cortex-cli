import { Component } from "solid-js";

interface PlanSummaryProps {
  summary: string;
  questionsAnswered: number;
  totalQuestions: number;
  onExecute: () => void;
  onCancel: () => void;
  isExecuting?: boolean;
}

export const PlanSummary: Component<PlanSummaryProps> = (props) => {
  const isReady = () => props.questionsAnswered >= props.totalQuestions;

  return (
    <div class="plan-summary p-4 rounded-lg bg-card border border-border my-4">
      <div class="flex items-center gap-2 mb-3">
        <svg class="w-5 h-5 text-primary" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path
            stroke-linecap="round"
            stroke-linejoin="round"
            stroke-width="2"
            d="M9 5H7a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2V7a2 2 0 00-2-2h-2M9 5a2 2 0 002 2h2a2 2 0 002-2M9 5a2 2 0 012-2h2a2 2 0 012 2"
          />
        </svg>
        <h3 class="text-sm font-medium text-foreground">Plan Summary</h3>
        <span class="ml-auto text-xs text-muted-foreground">
          {props.questionsAnswered}/{props.totalQuestions} questions answered
        </span>
      </div>

      <div class="text-sm text-muted-foreground mb-4 whitespace-pre-wrap">{props.summary}</div>

      <div class="flex gap-2">
        <button
          onClick={() => props.onExecute()}
          disabled={!isReady() || props.isExecuting}
          class="flex-1 py-2 px-4 rounded bg-primary text-primary-foreground text-sm font-medium hover:bg-primary/90 disabled:opacity-50 disabled:cursor-not-allowed transition-colors duration-150"
        >
          {props.isExecuting ? "Executing..." : "Execute Plan"}
        </button>
        <button
          onClick={() => props.onCancel()}
          disabled={props.isExecuting}
          class="py-2 px-4 rounded bg-secondary text-secondary-foreground text-sm hover:bg-secondary/80 disabled:opacity-50 transition-colors duration-150"
        >
          Cancel
        </button>
      </div>
    </div>
  );
};
