# Edge Cases and Limits Report

**Codebase:** Fabric CLI (`/root/project/fabric/cli`)  
**Analysis Focus:** Empty states, massive data scenarios, network failures, environment variables, boundary conditions

---

## 1. Empty State Handling

### [Severity: High] Empty Command Array
* **Location:** `/fabric-execpolicy/src/lib.rs:36-38`
* **The Scenario:** `evaluate()` called with empty command slice.
* **The Risk:** Handled correctly - returns `Decision::Deny`:
```rust
if command.is_empty() {
    return Decision::Deny;
}
```
* **Status:** ✓ Handled properly

### [Severity: Medium] Empty Input in Textarea
* **Location:** `/fabric-tui/src/bottom_pane/textarea.rs:51`
* **The Scenario:** Empty textarea accessed.
* **The Risk:** `is_empty()` correctly handles single empty line:
```rust
pub fn is_empty(&self) -> bool {
    self.lines.len() == 1 && self.lines[0].is_empty()
}
```
* **Status:** ✓ Handled properly

### [Severity: Medium] Empty Session History
* **Location:** `/fabric-tui/src/app/mod.rs`
* **The Scenario:** TUI opened with no previous messages.
* **The Risk:** Welcome screen shown correctly. No crash on empty history.
* **Status:** ✓ Handled with welcome message

### [Severity: Medium] Empty API Response
* **Location:** `/fabric-core/src/api_client.rs`
* **The Scenario:** API returns 200 OK with empty body.
* **The Risk:** JSON parsing of empty string fails silently or panics depending on expected type.
* **Suggestion:** Check for empty body before parsing.

### [Severity: Low] Empty Config File
* **Location:** `/fabric-core/src/config/loader.rs:27-35`
* **The Scenario:** config.toml exists but is empty.
* **The Risk:** TOML parses empty string as empty table, returning defaults.
* **Status:** ✓ Handled gracefully

### [Severity: Low] Empty Search Pattern
* **Location:** `/fabric-core/src/tools/handlers/file_ops.rs`
* **The Scenario:** Search called with empty pattern.
* **The Risk:** Should match all files or return error. Currently unclear behavior.
* **Suggestion:** Explicitly handle empty pattern case.

---

## 2. Massive Data Scenarios

### [Severity: High] Unbounded Input Buffer
* **Location:** `/fabric-tui/src/bottom_pane/textarea.rs`
* **The Scenario:** User pastes 1GB of text via clipboard.
* **The Risk:** No size limit enforced:
```rust
pub fn insert_text(&mut self, text: &str) {
    // No size check
    for (i, part) in text.split('\n').enumerate() {
```
* **Impact:** Memory exhaustion, OOM kill.
* **Suggestion:** Limit input to reasonable size (e.g., 10MB). Truncate with warning.

### [Severity: High] Unbounded Undo Stack Size
* **Location:** `/fabric-tui/src/bottom_pane/textarea.rs:73`
* **The Scenario:** User edits 100MB document 100 times.
* **The Risk:** Undo stack limited by count (100) not size. 100 × 100MB = 10GB.
* **Suggestion:** Implement size-based limit on undo stack.

### [Severity: High] Streaming Buffer Unbounded
* **Location:** `/fabric-tui/src/app/mod.rs:452`
* **The Scenario:** LLM produces extremely long response (runaway generation).
* **The Risk:** `streaming_buffer.push_str()` has no limit.
* **Suggestion:** Cap buffer size, implement pagination for long responses.

### [Severity: Medium] Large File Read
* **Location:** `/fabric-core/src/tools/handlers/file_ops.rs:33-56`
* **The Scenario:** Read tool called on 10GB file.
* **The Risk:** Entire file loaded into memory:
```rust
let content = match fs::read_to_string(&path) {
    Ok(c) => c,  // All in memory!
```
* **Suggestion:** Implement streaming read, enforce size limits.

### [Severity: Medium] Deep Directory Recursion
* **Location:** `/fabric-core/src/tools/handlers/file_ops.rs:162-186`
* **The Scenario:** Search in directory with 1 million files or symlink loops.
* **The Risk:** Stack overflow from deep recursion. No depth limit:
```rust
fn search_files_recursive(...) {
    if entry_path.is_dir() {
        search_files_recursive(&entry_path, ...);  // No depth limit
```
* **Suggestion:** Add depth limit, detect cycles, use iterative approach.

### [Severity: Medium] Many Concurrent Tool Calls
* **Location:** `/fabric-tui/src/app/mod.rs`
* **The Scenario:** Agent issues 1000 concurrent tool calls.
* **The Risk:** `active_tools` HashMap grows unbounded:
```rust
pub(crate) active_tools: HashMap<String, usize>,
```
* **Suggestion:** Limit concurrent tool calls.

### [Severity: Low] Long File Paths
* **Location:** Various
* **The Scenario:** File path exceeds PATH_MAX (4096 on Linux).
* **The Risk:** OS-level errors, unclear error messages.
* **Suggestion:** Validate path length before operations.

---

## 3. Network Failure Scenarios

### [Severity: High] No Retry on Connection Errors
* **Location:** `/fabric-core/src/api_client.rs:40-67`
* **The Scenario:** Network unreachable during API call.
* **The Risk:** `is_retryable_status()` only checks HTTP status codes, not connection failures:
```rust
fn is_retryable_status(status: StatusCode) -> bool {
    matches!(status, TOO_MANY_REQUESTS | SERVICE_UNAVAILABLE | ...)
}
```
Connection errors bypass retry logic.
* **Suggestion:** Also retry on `reqwest::Error` with `is_connect()` or `is_timeout()`.

### [Severity: High] Infinite Polling on Network Issues
* **Location:** `/fabric-login/src/device_code_auth.rs:81-127`
* **The Scenario:** Network fails during device code polling.
* **The Risk:** `tokio::time::sleep(interval).await` continues even if requests fail.
* **Suggestion:** Track consecutive failures, abort after threshold.

### [Severity: Medium] DNS Resolution Failures
* **Location:** `/fabric-core/src/tools/handlers/fetch_url.rs`
* **The Scenario:** DNS server unreachable.
* **The Risk:** Timeout on DNS rather than quick failure. No specific handling.
* **Suggestion:** Set DNS timeout separately from request timeout.

### [Severity: Medium] Partial Response Handling
* **Location:** `/fabric-core/src/api_client.rs`
* **The Scenario:** Connection drops mid-response.
* **The Risk:** Incomplete JSON may parse with unexpected results.
* **Suggestion:** Validate response completeness, check Content-Length.

### [Severity: Medium] SSL/TLS Errors
* **Location:** HTTP client usage throughout
* **The Scenario:** Certificate validation fails.
* **The Risk:** Generic error message doesn't help user fix issue.
* **Suggestion:** Provide specific SSL error messages with suggestions.

### [Severity: Low] IPv6-only Networks
* **Location:** Various network operations
* **The Scenario:** User on IPv6-only network accessing IPv4-only service.
* **The Risk:** Connection failures with unclear cause.
* **Suggestion:** Log protocol-specific errors.

---

## 4. Missing Environment Variables

### [Severity: High] FABRIC_HOME Not Set
* **Location:** `/fabric-core/src/config/loader.rs:5-18`
* **The Scenario:** FABRIC_HOME not set, no home directory.
* **The Risk:** Falls back to `dirs::home_dir()`, but may fail if HOME unset:
```rust
if let Ok(val) = std::env::var("FABRIC_HOME") { ... }
let mut home = dirs::home_dir().ok_or_else(|| {
    std::io::Error::new(..., "Home directory not found")
})?;
```
* **Suggestion:** Provide clearer error message about setting FABRIC_HOME.

### [Severity: Medium] Missing API Key Environment Variables
* **Location:** `/fabric-core/src/auth.rs:410-425`
* **The Scenario:** Expected OPENAI_API_KEY or similar not set.
* **The Risk:** Handled gracefully - checked before use. Good pattern.
* **Status:** ✓ Checked properly

### [Severity: Medium] SHELL Not Set
* **Location:** `/fabric-core/src/shell.rs:26-32`
* **The Scenario:** SHELL environment variable not set.
* **The Risk:** Returns `ShellType::Unknown`:
```rust
if let Ok(shell) = env::var("SHELL") {
    return Self::from_path(&shell);
}
// Falls through to Unknown
```
* **Suggestion:** Provide sensible default (/bin/sh) with warning.

### [Severity: Low] EDITOR Not Set
* **Location:** `/fabric-cli/src/main.rs:308`
* **The Scenario:** Config edit requested but EDITOR not set.
* **The Risk:** Handled with default:
```rust
let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".to_string());
```
* **Status:** ✓ Has fallback

### [Severity: Low] TERM Not Set
* **Location:** TUI initialization
* **The Scenario:** TERM environment variable missing.
* **The Risk:** Terminal capability detection may fail.
* **Suggestion:** Check and provide useful error message.

---

## 5. Boundary Conditions

### [Severity: High] Integer Overflow in Token Counting
* **Location:** `/fabric-tui/src/app/types.rs`
* **The Scenario:** Token count exceeds u64::MAX.
* **The Risk:** Extremely unlikely but should use saturating math.
* **Suggestion:** Use `saturating_add()` for token arithmetic.

### [Severity: Medium] Terminal Size Edge Cases
* **Location:** `/fabric-tui/src/tui.rs`
* **The Scenario:** Terminal reports 0x0 or 1x1 size.
* **The Risk:** Division by zero or layout failures:
```rust
let visible_height = chunks[1].height as usize;
let start = lines.len().saturating_sub(visible_height);
```
* **Suggestion:** Enforce minimum terminal size or graceful degradation.

### [Severity: Medium] Unicode Boundary Issues
* **Location:** `/fabric-tui/src/bottom_pane/textarea.rs`
* **The Scenario:** Cursor positioned at grapheme cluster boundary incorrectly.
* **The Risk:** Splitting multi-byte characters causes corruption:
```rust
fn byte_offset(&self, line_idx: usize, col: usize) -> usize {
    l.graphemes(true).take(col).map(|g| g.len()).sum()
}
```
* **Status:** ✓ Correctly uses grapheme iteration

### [Severity: Medium] File Size Limits
* **Location:** `/fabric-core/src/tools/handlers/file_ops.rs`
* **The Scenario:** Write tool called with content exceeding disk space.
* **The Risk:** Partial write leaves file corrupted.
* **Suggestion:** Check available space, use atomic writes.

### [Severity: Low] History Index Bounds
* **Location:** `/fabric-tui/src/app/mod.rs`
* **The Scenario:** Navigate history past bounds.
* **The Risk:** Index access protected by conditional:
```rust
Some(pos) if pos > 0 => pos - 1,
Some(pos) => pos,  // Stay at 0
```
* **Status:** ✓ Bounds checked

### [Severity: Low] Scroll Offset Bounds
* **Location:** `/fabric-tui/src/app/mod.rs:642`
* **The Scenario:** Scroll beyond content.
* **The Risk:** Uses `saturating_sub()` but may still display incorrectly.
* **Suggestion:** Clamp scroll to valid range.

---

## 6. Timeout Scenarios

### [Severity: High] Command Execution Timeout
* **Location:** `/fabric-core/src/tools/handlers/local_shell.rs:44`
* **The Scenario:** Command hangs for 120+ seconds.
* **The Risk:** Process killed but parent may still wait:
```rust
Err(_) => {
    let _ = child.kill().await;
    Ok(ToolResult::error(format!("Command timed out...")))
}
```
* **Suggestion:** Force kill after grace period, clean up properly.

### [Severity: Medium] API Request Timeout
* **Location:** `/fabric-core/src/api_client.rs:8`
* **The Scenario:** API doesn't respond within 30 seconds.
* **The Risk:** Request timeout but no handling of slow responses that just barely complete.
* **Suggestion:** Implement streaming timeout in addition to connection timeout.

### [Severity: Medium] Device Code Expiry
* **Location:** `/fabric-login/src/device_code_auth.rs:73`
* **The Scenario:** User doesn't complete auth within device code TTL.
* **The Risk:** Handled correctly:
```rust
if std::time::Instant::now() > expires_at {
    anyhow::bail!("device code expired");
}
```
* **Status:** ✓ Timeout handled

### [Severity: Low] Session Idle Timeout
* **Location:** Not implemented
* **The Scenario:** User walks away from active session.
* **The Risk:** No idle timeout - session remains active indefinitely.
* **Suggestion:** Implement optional idle timeout with warning.

---

## 7. Configuration Limits

### [Severity: Medium] No Validation of Config Values
* **Location:** `/fabric-core/src/config/loader.rs`
* **The Scenario:** Config contains invalid model name or negative timeout.
* **The Risk:** Values accepted and may cause downstream failures.
* **Suggestion:** Validate config values against schemas/ranges.

### [Severity: Medium] Max Sessions Not Enforced
* **Location:** `/fabric-core/src/config/loader.rs:56-63`
* **The Scenario:** User creates 10,000 sessions over time.
* **The Risk:** Session directory fills disk:
```rust
pub fn sessions_dir(fabric_home: &Path) -> PathBuf {
    fabric_home.join("sessions")  // No rotation
}
```
* **Suggestion:** Implement session cleanup based on age/count.

### [Severity: Low] Max Retries Configuration
* **Location:** `/fabric-core/src/api_client.rs:13`
* **The Scenario:** Config sets max_retries to 1000.
* **The Risk:** Extremely long retry loops on failures.
* **Suggestion:** Cap max_retries to reasonable value (e.g., 10).

---

## 8. Resource Exhaustion

### [Severity: High] No Memory Limits
* **Location:** System-wide
* **The Scenario:** Application consumes available RAM.
* **The Risk:** OOM killer terminates process without cleanup.
* **Suggestion:** Implement soft memory limits, graceful degradation.

### [Severity: Medium] File Descriptor Limits
* **Location:** Tool execution, file operations
* **The Scenario:** Many concurrent file operations.
* **The Risk:** "Too many open files" error.
* **Suggestion:** Track and limit concurrent file handles.

### [Severity: Medium] Thread Pool Exhaustion
* **Location:** Tokio runtime
* **The Scenario:** Many blocking operations on async runtime.
* **The Risk:** Thread pool saturates, deadlock possible.
* **Suggestion:** Use `spawn_blocking` for CPU-intensive work.

### [Severity: Low] Log File Growth
* **Location:** Not implemented
* **The Scenario:** Debug logging enabled long-term.
* **The Risk:** Log files grow unbounded.
* **Suggestion:** Implement log rotation.

---

## 9. Concurrent Access Scenarios

### [Severity: Medium] Multiple CLI Instances
* **Location:** Session files, config files
* **The Scenario:** User runs two fabric instances simultaneously.
* **The Risk:** Race conditions on shared files:
- Session files may be corrupted
- Auth tokens may conflict
* **Suggestion:** Implement file locking or instance detection.

### [Severity: Medium] Config File Modification During Run
* **Location:** `/fabric-core/src/config/loader.rs`
* **The Scenario:** User edits config.toml while CLI running.
* **The Risk:** Changes not detected, may cause inconsistent state.
* **Suggestion:** Watch config file, reload on change (optional).

### [Severity: Low] Concurrent Tool Execution
* **Location:** `/fabric-core/src/tools/`
* **The Scenario:** Multiple tools run concurrently on same file.
* **The Risk:** Read-modify-write races.
* **Suggestion:** Implement file locking for write operations.

---

## 10. Summary: Limit Recommendations

| Resource | Current Limit | Recommended Limit | Priority |
|----------|--------------|-------------------|----------|
| Input buffer | None | 10 MB | High |
| Streaming buffer | None | 100 MB | High |
| Undo stack | 100 items | 50 MB total | High |
| File read size | None | 100 MB | Medium |
| Directory recursion | None | 20 levels | Medium |
| Concurrent tools | None | 10 | Medium |
| Sessions | None | 1000 or 30 days | Medium |
| API retries | 3 | Max 10 | Low |
| Command timeout | 120s | Configurable | Low |
