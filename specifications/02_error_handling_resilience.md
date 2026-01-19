# Error Handling & Resilience Report

**Codebase:** Fabric CLI (`/root/project/fabric/cli`)  
**Analysis Focus:** Unwrap/expect usage, missing error handling, panic potential, graceful degradation

---

## 1. Unwrap/Expect Usage Analysis

### Summary Statistics
- **Total `.unwrap()` calls found:** 100+ (mostly in tests)
- **Total `.expect()` calls found:** 50+ (mostly in tests)
- **Non-test unwraps requiring attention:** ~20

### [Severity: High] Production Code Unwraps

#### Middleware Request ID
* **Location:** `/fabric-app-server/src/middleware.rs:46`
* **The Scenario:** Request ID header value creation uses unwrap:
```rust
HeaderValue::from_str(&request_id).unwrap()
```
* **The Risk:** If UUID generates invalid characters (shouldn't happen, but defensive coding matters), panic crashes server.
* **Suggestion:** Use `.expect("UUID should always produce valid header")` or handle error.

#### Tree-sitter Query Loading
* **Location:** `/fabric-tui/src/render/highlight.rs:81`
* **The Scenario:** Syntax highlighting query loading:
```rust
.expect("failed to load bash highlight query")
```
* **The Risk:** If embedded query is malformed (build-time issue), crashes at runtime.
* **Suggestion:** Return Result or gracefully disable highlighting.

#### Feedback View Digit Parsing
* **Location:** `/fabric-tui/src/bottom_pane/feedback_view.rs:205`
* **The Scenario:** Parses digit from char:
```rust
let idx = c.to_digit(10).unwrap() as usize;
```
* **The Risk:** If called with non-digit, panics.
* **Suggestion:** Match on `'0'..='9'` pattern first.

---

## 2. Missing Error Handling

### [Severity: High] HTTP Client Build Failure Not Propagated
* **Location:** `/fabric-core/src/tools/handlers/fetch_url.rs:19-23`
* **The Scenario:** HTTP client build failure silently falls back:
```rust
Self {
    client: reqwest::Client::builder()
        .timeout(...)
        .build()
        .unwrap_or_else(|_| reqwest::Client::new()),  // Silent fallback!
}
```
* **The Risk:** Client without configured timeout may hang indefinitely.
* **Suggestion:** Propagate error or log warning.

### [Severity: High] Terminal Init Errors
* **Location:** `/fabric-tui/src/tui.rs:75-84`
* **The Scenario:** Terminal initialization returns Result but callers may not handle gracefully.
* **The Risk:** Poor error message if terminal not available (e.g., running in cron job).
* **Suggestion:** Provide specific error messages for common failure modes.

### [Severity: Medium] Config Parse Errors Opaque
* **Location:** `/fabric-core/src/config/loader.rs:27-35`
* **The Scenario:** TOML parse error wrapped in generic IO error:
```rust
toml::from_str(&content).map_err(|e| {
    std::io::Error::new(std::io::ErrorKind::InvalidData, ...)
})
```
* **The Risk:** Users see "invalid data" without knowing which field is wrong.
* **Suggestion:** Include TOML error details with line/column.

### [Severity: Medium] OAuth Polling Errors Swallowed
* **Location:** `/fabric-login/src/device_code_auth.rs:96-127`
* **The Scenario:** Token polling continues silently on network errors.
* **The Risk:** User waits indefinitely during network issues.
* **Suggestion:** Show error to user, allow retry.

### [Severity: Medium] Keyring Errors Generic
* **Location:** `/fabric-keyring-store/src/lib.rs:40-47`
* **The Scenario:** Keyring errors converted to generic types:
```rust
Self::Keyring(error) => error.to_string(),
```
* **The Risk:** User can't distinguish permission denied from missing entry.
* **Suggestion:** Provide specific handling for common keyring failures.

---

## 3. Error Messages That Leak Information

### [Severity: High] Full Error in API Responses
* **Location:** `/fabric-core/src/api_client.rs:57-62`
* **The Scenario:** API errors include full response body:
```rust
let error_body = response.text().await.unwrap_or_default();
return Err(FabricError::ConnectionFailed {
    message: format!("HTTP {}: {}", status, error_body),
});
```
* **The Risk:** Error body may contain sensitive data, stack traces, or internal URLs.
* **Suggestion:** Sanitize error body, truncate, or only show in debug mode.

### [Severity: Medium] File Paths in Tool Errors
* **Location:** `/fabric-core/src/tools/handlers/file_ops.rs`
* **The Scenario:** Tool errors include full paths:
```rust
return Ok(ToolResult::error(format!(
    "File not found: {}",
    path.display()
)));
```
* **The Risk:** Reveals filesystem structure to LLM/user.
* **Suggestion:** Use relative paths in errors where possible.

### [Severity: Medium] Provider Name in Auth Errors
* **Location:** `/fabric-core/src/auth.rs:352`
* **The Scenario:** API key not found error includes provider:
```rust
Err(FabricError::ApiKeyNotFound { provider: provider.to_string() })
```
* **The Risk:** Minor - confirms which services are being used.
* **Suggestion:** Low priority, but consider generic "credentials not found" in some contexts.

---

## 4. Recovery Mechanisms

### [Severity: High] No Automatic Token Refresh
* **Location:** `/fabric-core/src/auth.rs:343-349`
* **The Scenario:** OAuth tokens expire but refresh not implemented:
```rust
if token.can_refresh() && self.config.auto_refresh {
    // Would refresh here in real implementation
}
```
* **The Risk:** Users logged out mid-session when token expires.
* **Suggestion:** Implement refresh flow. Queue requests during refresh.

### [Severity: Medium] No Session Recovery After Crash
* **Location:** `/fabric-tui/src/app/mod.rs`
* **The Scenario:** TUI crash loses in-progress work.
* **The Risk:** User loses typed input and unsaved context.
* **Suggestion:** Periodically autosave input buffer and state.

### [Severity: Medium] No Connection Retry for WebSocket
* **Location:** `/fabric-app-server/src/websocket.rs`
* **The Scenario:** WebSocket disconnect ends session.
* **The Risk:** Brief network glitch loses connection permanently.
* **Suggestion:** Implement reconnection with exponential backoff.

### [Severity: Low] No Graceful Degradation for Missing Features
* **Location:** Various
* **The Scenario:** Optional features fail if dependencies missing.
* **The Risk:** Entire app fails instead of disabling feature.
* **Suggestion:** Check feature availability and disable gracefully.

---

## 5. Graceful Degradation Patterns

### [Severity: Medium] Sandbox Availability Not Checked Early
* **Location:** `/fabric-sandbox/src/landlock.rs:24-37`
* **The Scenario:** Sandbox availability checked per-request:
```rust
fn check_available() -> bool {
    let status = Ruleset::default()...
```
* **The Risk:** Repeated checks add latency. Failure not communicated clearly.
* **Suggestion:** Check once at startup, warn if unavailable.

### [Severity: Medium] Missing Shell Fallback
* **Location:** `/fabric-core/src/shell.rs:98-115`
* **The Scenario:** Shell detection returns Unknown for unsupported shells.
* **The Risk:** Commands may fail with unhelpful error.
* **Suggestion:** Fall back to `sh` with warning.

### [Severity: Low] Clipboard Failure Silent
* **Location:** `/fabric-tui/src/clipboard.rs`
* **The Scenario:** Clipboard operations fail silently on some systems.
* **The Risk:** User thinks copy worked but nothing in clipboard.
* **Suggestion:** Show status indication for clipboard operations.

---

## 6. Panic Potential Analysis

### [Severity: High] Integer Overflow in Token Counter
* **Location:** `/fabric-tui/src/app/types.rs`
* **The Scenario:** Token usage stored as u64, summed from multiple sources.
* **The Risk:** Overflow in debug builds (release uses wrapping).
* **Suggestion:** Use `saturating_add()` explicitly.

### [Severity: Medium] Unbounded String Operations
* **Location:** `/fabric-tui/src/bottom_pane/textarea.rs`
* **The Scenario:** Text operations on very large inputs:
```rust
pub fn insert_text(&mut self, text: &str) {
    for (i, part) in text.split('\n').enumerate() {
        for c in part.chars() {
            self.insert_char_internal(c);
```
* **The Risk:** Memory exhaustion leading to panic.
* **Suggestion:** Check input size before processing.

### [Severity: Medium] Division Without Zero Check
* **Location:** Various display calculations
* **The Scenario:** Display math may divide by terminal dimensions.
* **The Risk:** Division by zero if terminal reports 0x0 size.
* **Suggestion:** Handle zero dimensions explicitly.

### [Severity: Low] Index Out of Bounds
* **Location:** Multiple array accesses
* **The Scenario:** Index access without bounds check:
```rust
self.input_history[new_pos].clone()
```
* **The Risk:** Panic if history modified concurrently.
* **Suggestion:** Use `.get()` with fallback.

---

## 7. Timeout and Retry Handling

### [Severity: High] No Timeout on Tool Execution
* **Location:** `/fabric-core/src/tools/handlers/local_shell.rs:44`
* **The Scenario:** Default timeout is 120 seconds, but some commands may hang indefinitely.
* **The Risk:** Agent stuck waiting for hung command.
* **Suggestion:** Allow per-command timeout configuration.

### [Severity: Medium] Retry Logic Not Consistent
* **Location:** `/fabric-core/src/api_client.rs:40-67`
* **The Scenario:** Only some status codes trigger retry:
```rust
fn is_retryable_status(status: StatusCode) -> bool {
    matches!(status, StatusCode::TOO_MANY_REQUESTS | ...)
}
```
* **The Risk:** Network errors (no response) not retried.
* **Suggestion:** Retry on connection errors too.

### [Severity: Medium] Device Code Polling Has Fixed Interval
* **Location:** `/fabric-login/src/device_code_auth.rs:80`
* **The Scenario:** Polling uses server-provided interval without backoff.
* **The Risk:** May hit rate limits under load.
* **Suggestion:** Implement exponential backoff on repeated attempts.

---

## 8. Resource Cleanup on Error

### [Severity: High] Terminal State May Not Restore
* **Location:** `/fabric-tui/src/tui.rs:65-73`
* **The Scenario:** Panic hook calls restore but error handling is incomplete:
```rust
pub fn restore() -> Result<()> {
    let _ = execute!(stdout(), PopKeyboardEnhancementFlags);  // Ignored
```
* **The Risk:** Terminal left in raw mode after certain crashes.
* **Suggestion:** Log restoration errors even if continuing.

### [Severity: Medium] Child Process Not Killed on Timeout
* **Location:** `/fabric-core/src/tools/handlers/local_shell.rs:70-75`
* **The Scenario:** Timeout triggers kill but doesn't wait:
```rust
Err(_) => {
    let _ = child.kill().await;  // Result ignored
```
* **The Risk:** Zombie processes if kill fails.
* **Suggestion:** Wait for process after kill, force SIGKILL if needed.

### [Severity: Medium] File Handles Not Always Closed
* **Location:** Various file operations
* **The Scenario:** File opened, error occurs during processing.
* **The Risk:** File handle leak until GC/drop.
* **Suggestion:** Use RAII patterns consistently.

---

## 9. Error Code Classification

### FabricError Variants Analysis

| Variant | Description | Handling Quality |
|---------|-------------|-----------------|
| `Io` | I/O operations | Good - wraps std::io::Error |
| `Config` | Configuration errors | Medium - needs more detail |
| `ApiKeyNotFound` | Missing credentials | Good - clear message |
| `Auth` | Authentication failures | Medium - could be more specific |
| `ConnectionFailed` | Network errors | Good - includes endpoint |
| `Timeout` | Operation timeout | Good - simple and clear |
| `Internal` | Catch-all | Poor - too generic |
| `InvalidInput` | Bad user input | Good - used appropriately |
| `ToolExecution` | Tool failures | Good - includes tool name |

### Recommendations for Error Handling

1. **Add error codes** for programmatic handling
2. **Implement error chaining** for full context
3. **Create user-facing error formatter** separate from debug
4. **Add telemetry** for error frequency tracking
5. **Implement circuit breaker** for repeated failures
