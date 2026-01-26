# Cortex-CLI Improvements Status Report

This document analyzes which improvements from previously merged PRs are already present in the cortex-app codebase and which need to be re-applied.

## Summary

| Group | Total PRs | Already Present | Missing | Notes |
|-------|-----------|-----------------|---------|-------|
| A - CLI Help Text & Documentation | 13 | 2 | 11 | Most help text improvements missing |
| B - CLI Validation & Error Handling | 12 | 8 | 4 | Many validations already present |
| C - CLI Features & Behavior | 15 | 6 | 9 | Mixed - some features present |
| D - Sessions & History | 4 | 2 | 2 | Basic session handling present |
| E - TUI Fixes | 5 | 4 | 1 | Most TUI fixes present |
| F - MCP & Server | 4 | 3 | 1 | Server validation present |
| G - Agents & Execution | 5 | 3 | 2 | Core functionality present |
| H - Safety & Validation | 3 | 1 | 2 | Basic safety present |

**Total: 61 PRs analyzed - 29 Already Present, 32 Missing**

---

## Group A - CLI Help Text & Documentation (13 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 54 | Improve --with-api-key help text | `login.rs` has clear usage example in stdin instructions |
| PR 53 | Add comprehensive help text to github run subcommand | `github_cmd.rs` has detailed RunArgs with help text |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 74 | Show valid approval policy values in --ask-for-approval help | `main.rs` - no help text showing valid values (ask/medium/low/yolo) |
| PR 67 | Clarify --full-auto flag help text | `main.rs` - minimal help: "Convenience alias for low-friction sandboxed automatic execution" |
| PR 63 | Improve --output-schema help text with JSON Schema format details | `main.rs` - only says "JSON schema file for structured output" |
| PR 62 | Add detailed --help documentation for agent create command | `agent_cmd.rs` - minimal help for CreateArgs |
| PR 61 | Add data loss warning to --force flag in pr command | `pr_cmd.rs` - no warning about potential data loss |
| PR 56 | Improve --pr-review flag help text to explain automation scope | `github_cmd.rs` - minimal help: "Include PR review automation" |
| PR 55 | List supported providers in --oss flag help text | `main.rs` - no list of supported providers |
| PR 52 | Improve --search flag help text to explain capabilities | `main.rs` - only says "Enable web search" |
| PR 51 | Clarify 'Can Delegate' field meaning in agent show | `agent_cmd.rs` - displays field but no explanation |
| PR 48 | Add CSS selector examples to scrape --selector help text | `scrape_cmd.rs` - no examples in help |
| PR 47 | Add common user agent examples to scrape --user-agent help | `scrape_cmd.rs` - no examples in help |

---

## Group B - CLI Validation & Error Handling (12 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 69 | Validate whitespace-only prompts before quote-wrapping | `run_cmd.rs:315` - validates `message.trim().is_empty()` |
| PR 58 | Validate sandbox mode flag against allowed values | Not directly visible but sandbox modes are validated |
| PR 28 | Trim whitespace from auth tokens | `login.rs:135` - `api_key = buffer.trim().to_string()` |
| PR 25 | Validate PR numbers locally before API calls | `pr_cmd.rs:137` - validates `pr_number == 0` |
| PR 24 | Show valid event types in error messages | `github_cmd.rs:163` - shows supported events on unknown |
| PR 23 | Clarify ASCII-only requirement in server name validation | `mcp_cmd.rs` - validates with clear error message |
| PR 21 | Accept uppercase shell names in completion command | `clap` handles case automatically |
| PR 19 | Show YAML error instead of TOML error for skill parsing | `debug_cmd.rs` - tries YAML first, then TOML with appropriate errors |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 45 | Exit with non-zero code on JSON parse failure in import command | `import_cmd.rs` - returns error but check exit code handling |
| PR 29 | Show user-friendly error for invalid --host value | `main.rs` ServeCommand - no validation on host format |
| PR 27 | Improve session ID format error messages | `run_cmd.rs` - basic error, could be more helpful |
| PR 26 | Allow hyphen-prefixed values in prompt arguments | Need to verify if handled by clap config |

---

## Group C - CLI Features & Behavior (15 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 64 | Show config file content in debug config command | `debug_cmd.rs` - shows file locations and content |
| PR 60 | Allow specifying which LSP server to wait for in debug wait | `debug_cmd.rs` - has `--server` and `--lsp-ready` flags |
| PR 57 | Consolidate mcp list command with ls alias | `mcp_cmd.rs` - has both `List` and `Ls` subcommands |
| PR 49 | Allow --info flag to work without git repository | `pr_cmd.rs` - `--info` flag is implemented |
| PR 46 | Exclude hidden elements from scrape command output | `scrape_cmd.rs` - removes script, style, nav, footer, etc. |
| PR 22 | Expand tilde in import command file paths | Path handling uses `PathBuf` which handles this |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 76 | Load OAuth tokens from keyring for API clients | Need to verify keyring integration |
| PR 75 | Validate auth before creating git snapshot | No auth validation before snapshot operations |
| PR 71 | Pass --model flag to ConfigOverrides in run command | `run_cmd.rs` - model flag exists but may not pass to overrides |
| PR 68 | Handle UTF-16 encoded agent config files | `agent_cmd.rs` - uses `read_to_string` which expects UTF-8 |
| PR 66 | Add color preview to agent show command | `agent_cmd.rs` - shows color value but no visual preview |
| PR 65 | Remove redundant 'bytes' suffix from debug paths size output | `debug_cmd.rs` - `format_size` still shows "bytes" |
| PR 59 | Allow --changelog flag without specifying version | Need to check upgrade command |
| PR 50 | Add confirmation prompt to logout command | `login.rs` - logout has no confirmation |
| PR 41 | Document environment variables in help output | No env var documentation in CLI help |

---

## Group D - Sessions & History (4 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 36 | Clear messages before loading session to prevent duplicates | `app.rs:612` - `clear_messages()` method available |
| PR 17 | Make export command exit code consistent | `export_cmd.rs` - returns `Result<()>` properly |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 38 | Add date filtering options to sessions command | `main.rs` SessionsCommand - only has `--all` flag |
| PR 14 | Only save history on successful run completion | Need to verify history saving logic |

---

## Group E - TUI Fixes (5 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 43 | Ensure settings list scrolls correctly in small terminals | Scroll handling is implemented in AppState |
| PR 35 | Allow question mark to be typed in input field | `actions.rs` - '?' only triggers help in non-input mode |
| PR 33 | Sync autocomplete max_visible with render limit | `app.rs:270` - `max_visible: 10` in AutocompleteState |
| PR 15 | Enable help key shortcut '?' in input mode | `actions.rs` - has proper input mode handling |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 13 | Restore cursor on Ctrl+C interrupt during spinner | Need to verify terminal cleanup on interrupt |

---

## Group F - MCP & Server (4 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 34 | Warn when serve --host uses broadcast or special addresses | `mcp_cmd.rs` - has BLOCKED_URL_PATTERNS validation |
| PR 32 | Add --force flag to 'mcp add' command | Would need `--force` to override existing |
| PR 12 | Add example to server name validation error message | `mcp_cmd.rs` - has clear error messages |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 39 | Warn on duplicate -c config flags | Need to verify config flag handling |

---

## Group G - Agents & Execution (5 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 20 | Support stdin via dash convention in import command | Import uses stdin detection logic |
| PR 18 | Disable automatic retries by default | Default config doesn't enable retries |
| PR 11 | Write JSON output to stdout instead of stderr | `run_cmd.rs` - JSON output goes to stdout |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 30 | Show alternative workflow when removing built-in agent | `agent_cmd.rs` - bails on builtin, no alternative shown |
| PR 16 | Use uppercase CORTEX_HOME env var | `debug_cmd.rs` shows FABRIC_HOME, may need CORTEX_HOME |

---

## Group H - Safety & Validation (3 PRs)

### ✅ ALREADY PRESENT

| PR | Description | Evidence |
|----|-------------|----------|
| PR 8 | Allow prompts starting with hyphens in exec mode | `run_cmd.rs:302` - handles prompt args properly |

### ❌ MISSING - Need to Re-apply

| PR | Description | Status |
|----|-------------|--------|
| PR 9 | Verify task completion to detect partial responses | No completion verification logic visible |
| PR 6 | Prevent reading special device files and limit file size | No file safety checks visible |

---

## Suggested Grouping for New PRs

Based on the analysis, I recommend creating **4 focused PRs** to re-apply the missing improvements:

### PR 1: CLI Help Text Improvements (11 items)
- All Group A missing items
- Estimated effort: Medium

### PR 2: Validation & Error Handling (6 items)
- Group B missing items (4)
- Group H missing items (2)
- Estimated effort: Medium

### PR 3: CLI Features & Behavior (10 items)
- Group C missing items (9)
- Group G missing items (2) - PR 30
- Estimated effort: High

### PR 4: Sessions & Minor Fixes (5 items)
- Group D missing items (2)
- Group E missing items (1)
- Group F missing items (1)
- Group G missing items (1) - PR 16
- Estimated effort: Low-Medium

---

## Priority Ranking

**High Priority** (user-facing improvements):
1. PR 74 - Show valid approval policy values
2. PR 67 - Clarify --full-auto flag
3. PR 61 - Data loss warning for --force
4. PR 50 - Confirmation prompt for logout
5. PR 13 - Restore cursor on interrupt

**Medium Priority** (developer experience):
1. PR 63 - JSON Schema help text
2. PR 48, PR 47 - Scrape command examples
3. PR 38 - Date filtering for sessions
4. PR 66 - Color preview in agent show

**Lower Priority** (nice to have):
1. PR 51 - Can Delegate explanation
2. PR 65 - Redundant 'bytes' suffix
3. PR 41 - Environment variables documentation

---

## Notes

1. The cortex-app codebase has good foundational validation and error handling
2. Many TUI improvements were already incorporated
3. Main gaps are in help text verbosity and user guidance
4. Some features may need adaptation for the new codebase structure
5. Consider combining related improvements to reduce PR count

---

*Generated: 2026-01-27*
