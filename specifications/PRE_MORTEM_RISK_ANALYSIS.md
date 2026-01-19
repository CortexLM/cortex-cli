# Fabric CLI Pre-Mortem Risk Analysis

**Analysis Date:** 2024-12-09  
**Scope:** All crates in /root/project/fabric/cli  
**Analyst:** Pre-mortem Risk Analyst (Automated)

---

## Executive Summary

This pre-mortem analysis of the Fabric CLI codebase identifies **47 significant risks** across security, reliability, resource management, and UI/UX categories. The codebase demonstrates good architectural patterns overall but contains several areas requiring immediate attention.

### Risk Distribution
| Severity | Count |
|----------|-------|
| Critical | 5 |
| High | 12 |
| Medium | 18 |
| Low | 12 |

### Top 3 Critical Concerns
1. **LocalShellHandler operates without sandbox** - Commands run with DangerFullAccess mode by default
2. **Auth file stored in plaintext JSON** - Credentials written to disk without encryption
3. **FetchUrl SSRF validation is bypassable** - Private IP detection has gaps

---

## 1. Critical Issues (Must Fix Immediately)

### [Critical] 1.1 LocalShellHandler Executes Without Sandbox
**Location:** `/fabric-core/src/tools/handlers/local_shell.rs:29-77`

**The Scenario:** Agent requests Execute tool to run arbitrary shell command.

**The Risk:** Despite having Landlock/Seatbelt/seccomp sandbox infrastructure, the LocalShellHandler explicitly runs commands WITHOUT sandbox restrictions. The comment on line 7 states: "NOTE: Fabric uses DangerFullAccess by default - no sandbox restrictions."

**Impact:** Complete system compromise if agent is manipulated to run malicious commands. No filesystem or network restrictions apply.

**Suggestion:** Enable sandbox by default with opt-out flag. Use `apply_with_network_filter()` before spawning child process.

---

### [Critical] 1.2 Authentication File Stored in Plaintext
**Location:** `/fabric-login/src/lib.rs:140-157`

**The Scenario:** User logs in with `--with-api-key` or OAuth flow completes.

**The Risk:** Auth data including API keys and OAuth tokens written to `~/.fabric/auth.json` in plaintext JSON. While file permissions are set to 0600 on Unix, this still allows:
- Any process running as the user to read keys
- Keys visible in plaintext if backup software copies the file
- Memory-mapped file access

```rust
fn save_to_file(fabric_home: &Path, data: &AuthData) -> Result<()> {
    // ...
    let json = serde_json::to_string_pretty(data)?;  // Plaintext!
    std::fs::write(&path, json)?;
```

**Impact:** API key theft, account compromise, financial impact from unauthorized API usage.

**Suggestion:** Encrypt auth data at rest using a key derived from keyring or OS secure enclave. Consider only storing keyring-backed credentials.

---

### [Critical] 1.3 SSRF Validation Gaps in FetchUrl
**Location:** `/fabric-core/src/tools/handlers/fetch_url.rs:43-76`

**The Scenario:** Agent uses FetchUrl tool with a crafted URL.

**The Risk:** The `is_local_or_private_url()` function has several bypass vectors:
1. IPv6 addresses not comprehensively blocked (e.g., `http://[::ffff:127.0.0.1]/`)
2. DNS rebinding attacks not prevented
3. URL-encoded IP addresses may bypass string matching
4. `0177.0.0.1` (octal) or `2130706433` (decimal) representations not blocked
5. No check for redirects to internal addresses

```rust
fn is_local_or_private_url(url: &str) -> bool {
    let url_lower = url.to_lowercase();
    if url_lower.contains("localhost") // Simple string match!
```

**Impact:** Server-Side Request Forgery enabling internal network scanning, metadata service access (cloud environments), or local service exploitation.

**Suggestion:** Parse URL properly, resolve DNS, and validate resolved IP against comprehensive blocklist. Follow redirects with same validation. Consider using a dedicated SSRF-safe HTTP client.

---

### [Critical] 1.4 Secret File Store Writes API Keys in Plaintext
**Location:** `/fabric-core/src/secrets.rs:146-170`

**The Scenario:** Application stores secrets via FileSecretStore.

**The Risk:** `FileSecretStore.save()` serializes secrets including raw API key values to JSON files:

```rust
#[derive(Serialize, Deserialize)]
struct StoredSecret {
    value: String,  // The actual secret!
    // ...
}
```

**Impact:** Secrets exposed in filesystem, backups, logs, or memory dumps.

**Suggestion:** Never persist secrets in plaintext. Use OS keychain exclusively or implement proper encryption with secure key management.

---

### [Critical] 1.5 Process Hardening Only in Release Builds
**Location:** `/fabric-cli/src/main.rs:160-163`, `/fabric-process-hardening/src/lib.rs`

**The Scenario:** Developer runs debug build during testing.

**The Risk:** The `#[ctor::ctor]` hardening only applies with `#[cfg(not(debug_assertions))]`:

```rust
#[cfg(not(debug_assertions))]
#[ctor::ctor]
fn pre_main_hardening() {
    fabric_process_hardening::pre_main_hardening();
}
```

Debug builds have:
- Core dumps enabled (secrets in crash dumps)
- ptrace attachment allowed (debugger can read memory)
- LD_*/DYLD_* injection possible

**Impact:** Developer machines vulnerable to memory inspection, library injection, and credential theft during development.

**Suggestion:** Apply hardening in all builds. Use a separate "allow debug" flag if needed.

---

## 2. High Priority Issues

### [High] 2.1 Unbounded Input Buffer in Textarea
**Location:** `/fabric-tui/src/bottom_pane/textarea.rs`

**The Scenario:** User pastes extremely large text (>1GB) into input field.

**The Risk:** No size limit on input buffer:
```rust
pub fn insert_text(&mut self, text: &str) {
    self.delete_selection();
    self.save_undo();  // Full copy of text
    for (i, part) in text.split('\n').enumerate() {
        // Unbounded iteration
```

**Impact:** Memory exhaustion, OOM crash, potential denial of service.

**Suggestion:** Implement input size limits (e.g., 10MB). Show truncation warning.

---

### [High] 2.2 Unbounded Undo Stack
**Location:** `/fabric-tui/src/bottom_pane/textarea.rs:73`

**The Scenario:** User types 10,000 characters one at a time.

**The Risk:** Each keystroke saves full document to undo stack with only count limit (100), not size limit. With 100 copies of a 100MB document = 10GB memory.

**Impact:** Memory exhaustion over extended editing sessions.

**Suggestion:** Limit total undo stack size in bytes, not just count.

---

### [High] 2.3 Race Condition in Token Cache
**Location:** `/fabric-core/src/auth.rs:369-398`

**The Scenario:** Multiple concurrent requests check token cache.

**The Risk:** `TokenCache` uses interior mutability with HashMap operations that aren't atomic:

```rust
fn insert(&mut self, key: String, token: String, ttl: Duration) {
    if self.tokens.len() >= self.max_size {
        self.evict_expired();  // Modifies map
        if self.tokens.len() >= self.max_size {
            // Remove oldest - also modifies map
```

With async/await, concurrent `insert()` calls could corrupt internal state.

**Impact:** Data corruption, crashes, undefined behavior.

**Suggestion:** Use proper concurrent data structures (DashMap) or hold RwLock through entire operation.

---

### [High] 2.4 Command Injection via Shell Mode
**Location:** `/fabric-core/src/command_executor.rs:137-145`

**The Scenario:** Agent generates command with user-controlled data.

**The Risk:** `shell_mode()` concatenates command and args into single string passed to shell:

```rust
let full_command = if config.args.is_empty() {
    config.command.clone()
} else {
    format!("{} {}", config.command, config.args.join(" "))
};
```

If any argument contains shell metacharacters (`;`, `&&`, `|`, etc.), command injection is possible.

**Impact:** Arbitrary command execution.

**Suggestion:** Use direct exec (non-shell mode) by default. If shell required, properly escape/quote all arguments.

---

### [High] 2.5 Missing Timeout on Device Code Polling
**Location:** `/fabric-login/src/device_code_auth.rs:81-127`

**The Scenario:** User starts device code auth but never completes it.

**The Risk:** The polling loop only checks device code expiry (typically 15 minutes) but continues indefinitely:

```rust
loop {
    if std::time::Instant::now() > expires_at {
        anyhow::bail!("device code expired");
    }
    tokio::time::sleep(interval).await;
    // ... poll forever
```

**Impact:** Hung process consuming resources.

**Suggestion:** Add maximum polling duration or iteration count.

---

### [High] 2.6 Dangerous Pattern Detection is Incomplete
**Location:** `/fabric-core/src/safety.rs:80-92`

**The Scenario:** Agent generates command with novel destructive pattern.

**The Risk:** Pattern-based detection uses fixed regex list. Missing patterns include:
- `chmod -R 000 /`
- `chown -R nobody /`
- `find / -delete`
- `truncate -s 0 /etc/*`
- `echo "" > /dev/sda`
- Python/Ruby/Perl one-liners with equivalent effect

**Impact:** Dangerous commands may slip through safety analysis.

**Suggestion:** Expand pattern list, consider behavioral analysis, default to requiring approval for unknown commands.

---

### [High] 2.7 Webhook Signature Verification Disabled
**Location:** `/fabric-core/src/api_client.rs:363-367`

**The Scenario:** Webhook payload received by application.

**The Risk:** Verification always passes if no secret configured:

```rust
pub fn verify(&self, _payload: &[u8], _signature: &str) -> bool {
    self.secret.is_none()  // No secret = always valid!
}
```

**Impact:** Attackers can forge webhook payloads.

**Suggestion:** Require secret configuration for webhook handlers. Fail closed.

---

### [High] 2.8 Seatbelt Profile Allows Unrestricted Process Operations
**Location:** `/fabric-sandbox/src/seatbelt.rs:21-28`

**The Scenario:** Command runs under macOS Seatbelt sandbox.

**The Risk:** Profile allows `process-fork` and `process-exec` without restrictions:

```rust
; Allow basic process operations
(allow process-fork)
(allow process-exec)
```

This allows spawning arbitrary processes that may escape sandbox constraints.

**Impact:** Sandbox escape via child process.

**Suggestion:** Restrict exec to specific paths. Consider using sandbox-exec's inheritance behavior.

---

### [High] 2.9 Credential Store Doesn't Validate Provider Names
**Location:** `/fabric-core/src/auth.rs:183-190`

**The Scenario:** Malicious config or agent provides invalid provider name.

**The Risk:** No validation that provider name is alphanumeric/safe:

```rust
pub async fn set_api_key(&self, provider: &str, api_key: &str) -> Result<()> {
    let cred = ApiKeyCredential::new(provider, api_key);  // No validation
```

If provider names are used in file paths or shell commands, path traversal or injection possible.

**Impact:** Path traversal, configuration corruption.

**Suggestion:** Validate provider names against allowlist or strict pattern.

---

### [High] 2.10 TUI Event Stream Could Block Forever
**Location:** `/fabric-tui/src/tui.rs:185-220`

**The Scenario:** Terminal becomes unresponsive or detached.

**The Risk:** `event_stream()` loops forever with `select!` but no timeout branch:

```rust
loop {
    select! {
        Some(Ok(event)) = crossterm_events.next() => { ... }
        result = draw_rx.recv() => { ... }
        // No timeout!
    }
}
```

**Impact:** Application hangs indefinitely on terminal issues.

**Suggestion:** Add periodic timeout to check for termination conditions.

---

### [High] 2.11 Execpolicy Logic is Incomplete
**Location:** `/fabric-execpolicy/src/lib.rs:49-75`

**The Scenario:** Agent generates dangerous but unlisted command.

**The Risk:** Policy only checks a small set of patterns:

```rust
fn is_dangerous(&self, program: &str, args: &str) -> bool {
    if program == "rm" && args.contains("-rf") && args.contains(" /") { ... }
    if program == "dd" && args.contains("/dev/sd") { ... }
    if program.starts_with("mkfs") { ... }
    // That's it!
```

Missing: `shred`, `mount`, `fdisk`, `crontab`, `chmod 777 -R /`, etc.

**Impact:** Dangerous commands execute without policy check.

**Suggestion:** Integrate with safety.rs comprehensive analysis. Default deny unknown commands.

---

### [High] 2.12 Git Push Allowed Without Approval in Some Flows
**Location:** `/fabric-core/src/safety.rs:105-117`

**The Scenario:** Agent runs git command via Execute tool.

**The Risk:** Safety analysis checks `git push` only when `git` is first argument:

```rust
if cmd_name == "git" && command.len() > 1 {
    let git_cmd = &command[1];
    if GIT_WRITE_COMMANDS.contains(git_cmd.as_str()) { ... }
```

But commands like `bash -c 'git push'` bypass this check entirely.

**Impact:** Unintended repository modifications pushed to remote.

**Suggestion:** Parse nested commands. Block push operations unless explicitly approved.

---

## 3. Medium Priority Issues

### [Medium] 3.1 Missing Rate Limiting on API Requests
**Location:** `/fabric-core/src/api_client.rs`

**The Scenario:** Application sends rapid API requests.

**The Risk:** No client-side rate limiting. If provider rate limits, exponential backoff exists but may still exhaust quotas.

**Suggestion:** Implement token bucket or sliding window rate limiting.

---

### [Medium] 3.2 Config Files Loaded Without Schema Validation
**Location:** `/fabric-core/src/config/loader.rs:27-35`

**The Scenario:** Malformed config.toml loaded.

**The Risk:** TOML parsing errors may crash or produce unexpected behavior:

```rust
toml::from_str(&content).map_err(|e| {
    std::io::Error::new(std::io::ErrorKind::InvalidData, ...)
})
```

**Suggestion:** Validate against JSON schema. Provide helpful error messages for invalid config.

---

### [Medium] 3.3 Scroll Offset Can Go Negative
**Location:** `/fabric-tui/src/app/mod.rs:642`

**The Scenario:** User rapidly presses Page Down then Page Up.

**The Risk:** `saturating_sub` prevents underflow but `scroll_offset = usize::MAX` at top causes display issues.

**Suggestion:** Clamp scroll offset to valid range.

---

### [Medium] 3.4 Session Files Accumulate Without Cleanup
**Location:** `/fabric-core/src/config/loader.rs:56-63`

**The Scenario:** Long-term usage with many sessions.

**The Risk:** Sessions stored in `~/.fabric/sessions/` indefinitely:

```rust
pub fn sessions_dir(fabric_home: &Path) -> PathBuf {
    fabric_home.join("sessions")
}
```

**Impact:** Disk space exhaustion over time.

**Suggestion:** Implement session rotation/cleanup based on age or count.

---

### [Medium] 3.5 OAuth Token Refresh Not Implemented
**Location:** `/fabric-core/src/auth.rs:343-349`

**The Scenario:** OAuth access token expires.

**The Risk:** Comment indicates refresh should happen but code is stubbed:

```rust
if token.can_refresh() && self.config.auto_refresh {
    // Would refresh here in real implementation
}
```

**Impact:** Users logged out unexpectedly when tokens expire.

**Suggestion:** Implement token refresh flow.

---

### [Medium] 3.6 Path Traversal in resolve_path
**Location:** `/fabric-core/src/tools/context.rs` (implied by handlers)

**The Scenario:** Agent provides path like `../../etc/passwd`.

**The Risk:** Tool handlers call `context.resolve_path()` but may not validate result is within workspace.

**Suggestion:** Canonicalize paths and verify they're within allowed directories.

---

### [Medium] 3.7 Error Messages May Leak Sensitive Information
**Location:** Multiple files

**The Scenario:** API request fails with detailed error.

**The Risk:** Error messages may contain:
- File paths revealing system structure
- Partial API keys in URL errors
- Internal hostnames

**Suggestion:** Sanitize error messages before display. Log full details, show summary to user.

---

### [Medium] 3.8 Streaming Buffer Has No Size Limit
**Location:** `/fabric-tui/src/app/mod.rs:452`

**The Scenario:** LLM produces extremely long response.

**The Risk:** `streaming_buffer` grows without bound:

```rust
EventMsg::AgentMessageDelta(e) => {
    // ...
    self.streaming_buffer.push_str(&e.delta);  // Unbounded
```

**Impact:** Memory exhaustion from runaway LLM output.

**Suggestion:** Implement maximum buffer size with truncation.

---

### [Medium] 3.9 Keyring Entry Names Predictable
**Location:** `/fabric-login/src/lib.rs:29-32`

**The Scenario:** Attacker knows user uses Fabric.

**The Risk:** Fixed service/account names make keyring entries easily identifiable:

```rust
pub const KEYRING_SERVICE: &str = "fabric-cli";
pub const KEYRING_ACCOUNT: &str = "auth";
```

**Impact:** Targeted keyring attacks possible.

**Suggestion:** Use unique per-installation identifiers.

---

### [Medium] 3.10 Model Selector Hardcodes Single Model
**Location:** `/fabric-tui/src/app/mod.rs:47-58`

**The Scenario:** User tries to select model.

**The Risk:** Only one model hardcoded:

```rust
fn create_model_selector(current_model: &str) -> ModelSelector {
    let models = vec![
        SelectorModelInfo::new("anthropic/claude-opus-4.5", "Claude Opus 4.5")
```

**Impact:** User cannot select other models via TUI.

**Suggestion:** Load model list dynamically from config or API.

---

### [Medium] 3.11 File Search Recursion Has No Depth Limit
**Location:** `/fabric-core/src/tools/handlers/file_ops.rs:162-186`

**The Scenario:** Search in directory with deep symlink loops.

**The Risk:** `search_files_recursive` follows directory structure with no depth limit:

```rust
fn search_files_recursive(...) {
    if entry_path.is_dir() {
        search_files_recursive(&entry_path, ...);  // No depth check
```

**Impact:** Stack overflow or extremely long search times.

**Suggestion:** Add depth limit. Detect symlink cycles.

---

### [Medium] 3.12 Glob Pattern Matching Not Escaped
**Location:** `/fabric-core/src/tools/handlers/file_ops.rs:189-210`

**The Scenario:** User searches for file named `[test].txt`.

**The Risk:** Simple glob matching may misinterpret special characters as patterns.

**Suggestion:** Escape literal brackets and special chars in filename matching.

---

### [Medium] 3.13 Terminal Restore May Fail Silently
**Location:** `/fabric-tui/src/tui.rs:65-73`

**The Scenario:** Application crashes during alternate screen mode.

**The Risk:** `restore()` ignores errors:

```rust
pub fn restore() -> Result<()> {
    let _ = execute!(stdout(), PopKeyboardEnhancementFlags);  // Ignoring result
```

**Impact:** Terminal left in bad state after crash.

**Suggestion:** Log errors even if continuing.

---

### [Medium] 3.14 No Input Validation on User Messages
**Location:** `/fabric-tui/src/app/mod.rs`

**The Scenario:** User enters control characters or extremely long message.

**The Risk:** User input passed directly to backend without sanitization.

**Impact:** Terminal rendering issues, backend parsing problems.

**Suggestion:** Sanitize control characters. Enforce message length limits.

---

### [Medium] 3.15 PKCE Verifier Uses Basic Random
**Location:** `/fabric-login/src/pkce.rs:54-60`

**The Scenario:** OAuth PKCE flow initiated.

**The Risk:** Uses `rand::rng()` without explicit CSPRNG requirement:

```rust
fn generate_verifier() -> String {
    let mut rng = rand::rng();
    let bytes: Vec<u8> = (0..32).map(|_| rng.random()).collect();
```

While `rand` defaults to secure RNG, explicit CSPRNG usage is best practice for security-critical code.

**Suggestion:** Explicitly use `rand::rngs::OsRng` or `thread_rng()` for cryptographic operations.

---

### [Medium] 3.16 Command Output Capture May Block
**Location:** `/fabric-core/src/tools/handlers/local_shell.rs:56-63`

**The Scenario:** Command produces output faster than read.

**The Risk:** Sequential stdout then stderr reading could block:

```rust
if let Some(mut out) = child.stdout.take() {
    let _ = out.read_to_string(&mut stdout).await;
}
if let Some(mut err) = child.stderr.take() {
    let _ = err.read_to_string(&mut stderr).await;
```

If stdout fills buffer while reading stderr, deadlock possible.

**Suggestion:** Read stdout and stderr concurrently.

---

### [Medium] 3.17 Approval Request Can Stall Session
**Location:** `/fabric-tui/src/app/mod.rs:522`

**The Scenario:** Approval request displayed but user steps away.

**The Risk:** `pending_approval` blocks further processing with no timeout.

**Impact:** Session frozen indefinitely waiting for user.

**Suggestion:** Add approval timeout with auto-deny.

---

### [Medium] 3.18 MCP Server is Placeholder
**Location:** `/fabric-mcp-server/src/lib.rs`

**The Scenario:** User tries to use MCP functionality.

**The Risk:** Entire module is empty placeholder:

```rust
pub struct McpServer;  // That's the whole file
```

**Impact:** MCP functionality non-functional.

**Suggestion:** Implement or remove from crate list.

---

## 4. Low Priority Issues

### [Low] 4.1 Many .unwrap() Calls in Test Code
**Location:** Multiple test files

**The Scenario:** Test assertion failure.

**The Risk:** Unwrap panics provide poor error messages in tests.

**Suggestion:** Use `.expect("descriptive message")` in tests.

---

### [Low] 4.2 Debug Logging May Include Sensitive Data
**Location:** Multiple tracing calls

**The Scenario:** Debug logging enabled.

**The Risk:** Trace calls may include API responses containing user data.

**Suggestion:** Audit trace statements for sensitive data. Add redaction helpers.

---

### [Low] 4.3 Hardcoded Client ID
**Location:** `/fabric-login/src/lib.rs:24`

**The Scenario:** OAuth client ID exposed.

**The Risk:** `CLIENT_ID: &str = "fabric-cli"` is hardcoded and not actually secret, but makes client impersonation trivial.

**Suggestion:** Use per-installation client IDs if possible.

---

### [Low] 4.4 TODO Comments Indicate Incomplete Implementation
**Location:** Multiple files

**The Scenario:** Code reaches TODO branch.

**The Risk:** Multiple `// TODO:` comments indicating incomplete features.

**Suggestion:** Track and prioritize completion.

---

### [Low] 4.5 No Audit Logging
**Location:** System-wide

**The Scenario:** Security incident investigation.

**The Risk:** No audit trail of commands executed, files modified, or API calls made.

**Suggestion:** Implement audit logging with tamper-evident storage.

---

### [Low] 4.6 Color Support Detection Cached
**Location:** `/fabric-tui/src/tui.rs:103`

**The Scenario:** Terminal color support changes.

**The Risk:** `supports_color::on_cached()` caches result permanently.

**Impact:** Terminal may render incorrectly if moved between terminals.

**Suggestion:** Refresh color support on focus regain.

---

### [Low] 4.7 Input History Stored in Memory Only
**Location:** `/fabric-tui/src/app/mod.rs`

**The Scenario:** TUI restarts.

**The Risk:** Input history lost on restart.

**Impact:** Poor user experience.

**Suggestion:** Persist history to disk (with privacy considerations).

---

### [Low] 4.8 No Version Check for Config Files
**Location:** `/fabric-core/src/config/loader.rs`

**The Scenario:** Config format changes between versions.

**The Risk:** Old config files may fail to parse or behave unexpectedly.

**Suggestion:** Add config version field with migration support.

---

### [Low] 4.9 Fixed User Agent String
**Location:** `/fabric-core/src/api_client.rs:20`

**The Scenario:** API requests sent.

**The Risk:** Hardcoded `fabric-cli/0.1.0` doesn't reflect actual version.

**Suggestion:** Use version from Cargo.toml via env! macro.

---

### [Low] 4.10 Shell Completion Generation is Basic
**Location:** `/fabric-cli/src/main.rs:238`

**The Scenario:** User generates shell completions.

**The Risk:** Only basic completions generated, missing dynamic completions for models, sessions, etc.

**Suggestion:** Implement rich completion scripts.

---

### [Low] 4.11 Spinner Animation Always Runs
**Location:** `/fabric-tui/src/spinner.rs`

**The Scenario:** Low-power device or accessibility mode.

**The Risk:** Animation consumes CPU even when not visible.

**Suggestion:** Pause animations when terminal unfocused or in background.

---

### [Low] 4.12 Windows Sandbox Not Implemented
**Location:** `/fabric-sandbox/src/windows.rs`

**The Scenario:** Windows user tries sandbox.

**The Risk:** Windows sandbox is stub with no implementation.

**Suggestion:** Implement Windows restricted token/Job Object sandbox or clearly document limitation.

---

## 5. Recommendations Summary

### Immediate Actions
1. Enable sandbox by default in LocalShellHandler
2. Encrypt auth data at rest
3. Implement comprehensive SSRF protection
4. Apply process hardening in all builds
5. Add input size limits throughout

### Short-term Improvements
1. Implement OAuth token refresh
2. Add rate limiting to API client
3. Expand dangerous command patterns
4. Add audit logging
5. Implement approval timeouts

### Long-term Architecture
1. Consider privilege separation architecture
2. Implement formal security model for command execution
3. Add comprehensive integration testing for security scenarios
4. Consider fuzzing critical parsing code
5. Establish security review process for tool handlers

---

## Appendix A: Files Analyzed

- fabric-app-server/src/*.rs
- fabric-apply-patch/src/*.rs
- fabric-cli/src/*.rs
- fabric-common/src/*.rs
- fabric-core/src/**/*.rs
- fabric-exec/src/*.rs
- fabric-execpolicy/src/*.rs
- fabric-feedback/src/*.rs
- fabric-file-search/src/*.rs
- fabric-keyring-store/src/*.rs
- fabric-login/src/*.rs
- fabric-mcp-server/src/*.rs
- fabric-mcp-types/src/*.rs
- fabric-otel/src/*.rs
- fabric-process-hardening/src/*.rs
- fabric-protocol/src/**/*.rs
- fabric-sandbox/src/*.rs
- fabric-tui/src/**/*.rs
- fabric-utils/*/src/*.rs

---

## Appendix B: Methodology

This analysis was conducted using:
1. Static code review of all Rust source files
2. Pattern matching for common vulnerability indicators (unwrap, unsafe, shell execution)
3. Data flow analysis for credential handling paths
4. Architecture review for security boundaries
5. Threat modeling for external attack surfaces

No dynamic testing or fuzzing was performed. Findings should be verified with runtime testing.
