/**
 * GitHub Store
 *
 * Manages GitHub repository, pull request, and issue state for the application.
 * Provides reactive state management for GitHub operations via Tauri backend.
 */

import { createStore } from "solid-js/store";
import { invoke } from "@tauri-apps/api/core";

// ============================================================
// Types
// ============================================================

/**
 * Represents a GitHub repository.
 */
export interface GitHubRepo {
  id: number;
  name: string;
  full_name: string;
  description: string | null;
  default_branch: string;
  private: boolean;
  html_url: string;
}

/**
 * Represents a GitHub pull request.
 */
export interface GitHubPr {
  number: number;
  title: string;
  body: string | null;
  state: string;
  html_url: string;
  head_branch: string;
  base_branch: string;
  author: string;
  created_at: string;
  updated_at: string;
  draft: boolean;
  mergeable: boolean | null;
}

/**
 * Represents a GitHub issue.
 */
export interface GitHubIssue {
  number: number;
  title: string;
  body: string | null;
  state: string;
  html_url: string;
  author: string;
  labels: string[];
  created_at: string;
  updated_at: string;
}

/**
 * Represents a GitHub check run status.
 */
export interface GitHubCheck {
  name: string;
  status: string;
  conclusion: string | null;
  html_url: string | null;
}

/**
 * Internal state shape for the GitHub store.
 */
interface GitHubState {
  selectedRepo: GitHubRepo | null;
  selectedPr: GitHubPr | null;
  selectedIssue: GitHubIssue | null;
  repos: GitHubRepo[];
  prs: GitHubPr[];
  issues: GitHubIssue[];
  checks: GitHubCheck[];
  isLoadingRepos: boolean;
  isLoadingPrs: boolean;
  isLoadingIssues: boolean;
  isLoadingChecks: boolean;
  error: string | null;
}

// ============================================================
// Store Initialization
// ============================================================

const [state, setState] = createStore<GitHubState>({
  selectedRepo: null,
  selectedPr: null,
  selectedIssue: null,
  repos: [],
  prs: [],
  issues: [],
  checks: [],
  isLoadingRepos: false,
  isLoadingPrs: false,
  isLoadingIssues: false,
  isLoadingChecks: false,
  error: null,
});

// ============================================================
// Helper Functions
// ============================================================

/**
 * Parse repository owner and name from provided parameters or selected repo.
 *
 * @param owner - Optional owner override
 * @param repo - Optional repo name override
 * @returns Parsed owner/repo object or null if unavailable
 */
function parseRepoInfo(owner?: string, repo?: string): { owner: string; repo: string } | null {
  if (owner && repo) {
    return { owner, repo };
  }

  const selected = state.selectedRepo;
  if (!selected) {
    return null;
  }

  const parts = selected.full_name.split("/");
  if (parts.length !== 2) {
    return null;
  }

  return { owner: parts[0], repo: parts[1] };
}

/**
 * Extract error message from unknown error type.
 *
 * @param err - The error to extract message from
 * @param fallback - Fallback message if extraction fails
 * @returns Error message string
 */
function extractErrorMessage(err: unknown, fallback: string): string {
  if (err instanceof Error) {
    return err.message;
  }
  if (typeof err === "string") {
    return err;
  }
  return fallback;
}

// ============================================================
// Actions
// ============================================================

/**
 * Load GitHub repositories for the authenticated user.
 *
 * @param limit - Maximum number of repositories to fetch (default: 50)
 */
async function loadRepos(limit?: number): Promise<void> {
  setState("isLoadingRepos", true);
  setState("error", null);

  try {
    const repos = await invoke<GitHubRepo[]>("list_github_repos", {
      limit: limit ?? 50,
    });
    setState("repos", repos);
  } catch (err) {
    const message = extractErrorMessage(err, "Failed to load repositories");
    setState("error", message);
  } finally {
    setState("isLoadingRepos", false);
  }
}

/**
 * Load pull requests for a repository.
 *
 * @param owner - Repository owner (optional if repo is selected)
 * @param repo - Repository name (optional if repo is selected)
 */
async function loadPrs(owner?: string, repo?: string): Promise<void> {
  const repoInfo = parseRepoInfo(owner, repo);
  if (!repoInfo) {
    return;
  }

  setState("isLoadingPrs", true);
  setState("error", null);

  try {
    const prs = await invoke<GitHubPr[]>("list_github_prs", {
      owner: repoInfo.owner,
      repo: repoInfo.repo,
      state: "open",
    });
    setState("prs", prs);
  } catch (err) {
    const message = extractErrorMessage(err, "Failed to load pull requests");
    setState("error", message);
  } finally {
    setState("isLoadingPrs", false);
  }
}

/**
 * Load issues for a repository.
 *
 * @param owner - Repository owner (optional if repo is selected)
 * @param repo - Repository name (optional if repo is selected)
 */
async function loadIssues(owner?: string, repo?: string): Promise<void> {
  const repoInfo = parseRepoInfo(owner, repo);
  if (!repoInfo) {
    return;
  }

  setState("isLoadingIssues", true);
  setState("error", null);

  try {
    const issues = await invoke<GitHubIssue[]>("list_github_issues", {
      owner: repoInfo.owner,
      repo: repoInfo.repo,
      state: "open",
    });
    setState("issues", issues);
  } catch (err) {
    const message = extractErrorMessage(err, "Failed to load issues");
    setState("error", message);
  } finally {
    setState("isLoadingIssues", false);
  }
}

/**
 * Select a repository and load its PRs and issues.
 *
 * @param repo - The repository to select, or null to deselect
 */
function selectRepo(repo: GitHubRepo | null): void {
  setState("selectedRepo", repo);
  setState("selectedPr", null);
  setState("selectedIssue", null);
  setState("prs", []);
  setState("issues", []);
  setState("checks", []);

  if (repo) {
    const parts = repo.full_name.split("/");
    if (parts.length === 2) {
      loadPrs(parts[0], parts[1]);
      loadIssues(parts[0], parts[1]);
    }
  }
}

/**
 * Select a pull request.
 *
 * @param pr - The pull request to select, or null to deselect
 */
function selectPr(pr: GitHubPr | null): void {
  setState("selectedPr", pr);
  setState("selectedIssue", null);
}

/**
 * Select an issue.
 *
 * @param issue - The issue to select, or null to deselect
 */
function selectIssue(issue: GitHubIssue | null): void {
  setState("selectedIssue", issue);
  setState("selectedPr", null);
}

/**
 * Clear all selections and associated data.
 */
function clearSelection(): void {
  setState({
    selectedRepo: null,
    selectedPr: null,
    selectedIssue: null,
    prs: [],
    issues: [],
    checks: [],
  });
}

/**
 * Clear the current error state.
 */
function clearError(): void {
  setState("error", null);
}

// ============================================================
// Export Store
// ============================================================

export const githubStore = {
  // State getters
  get selectedRepo() {
    return state.selectedRepo;
  },
  get selectedPr() {
    return state.selectedPr;
  },
  get selectedIssue() {
    return state.selectedIssue;
  },
  get repos() {
    return state.repos;
  },
  get prs() {
    return state.prs;
  },
  get issues() {
    return state.issues;
  },
  get checks() {
    return state.checks;
  },
  get isLoadingRepos() {
    return state.isLoadingRepos;
  },
  get isLoadingPrs() {
    return state.isLoadingPrs;
  },
  get isLoadingIssues() {
    return state.isLoadingIssues;
  },
  get isLoadingChecks() {
    return state.isLoadingChecks;
  },
  get error() {
    return state.error;
  },
  get hasToken() {
    return true;
  },

  // Actions
  loadRepos,
  loadPrs,
  loadIssues,
  selectRepo,
  selectPr,
  selectIssue,
  clearSelection,
  clearError,
};
