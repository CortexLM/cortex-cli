# Security Vulnerabilities Report

**Codebase:** Fabric CLI (`/root/project/fabric/cli`)  
**Analysis Focus:** Security vulnerabilities, credential handling, injection risks

---

## 1. Command Injection Risks

### [Severity: Critical] Shell Command Concatenation
* **Location:** `/fabric-core/src/command_executor.rs:137-145`
* **The Scenario:** When `shell_mode()` is enabled, the executor concatenates command and arguments into a single string passed to `sh -c` or `cmd /C`. An attacker controlling any argument can inject arbitrary shell commands using metacharacters.
* **The Risk:** Full remote code execution. If the LLM is manipulated to include `;rm -rf /` in an argument, it executes.
* **Suggestion:** 
  - Default to non-shell execution (direct exec)
  - When shell required, use proper argument escaping via `shell_escape()` from parse_command.rs
  - Consider using shell arrays instead of concatenation

### [Severity: High] Unsafe Command Parsing
* **Location:** `/fabric-core/src/parse_command.rs:108-170`
* **The Scenario:** Command parser tokenizes input with quote handling, but nested quotes or escape sequences may produce unexpected tokens.
* **The Risk:** Specially crafted commands could bypass safety checks by exploiting parser quirks.
* **Suggestion:**
  - Add comprehensive parser fuzzing
  - Validate parsed result matches expected structure
  - Consider using established shell parsing library

### [Severity: Medium] Git Command Bypass via Nested Execution
* **Location:** `/fabric-core/src/safety.rs:105-117`
* **The Scenario:** Safety analysis only checks first argument for `git` commands. Commands like `bash -c 'git push'` or `env git push` bypass detection.
* **The Risk:** Unintended git operations (push, force-push) execute without approval.
* **Suggestion:**
  - Parse entire command tree including subshells
  - Block write operations unless explicitly whitelisted

---

## 2. Path Traversal Vulnerabilities

### [Severity: High] File Operations Accept Arbitrary Paths
* **Location:** `/fabric-core/src/tools/handlers/file_ops.rs`
* **The Scenario:** Read, Write, and Edit handlers call `context.resolve_path()` which likely joins user input with cwd. Input like `../../../../etc/passwd` may escape workspace.
* **The Risk:** Read arbitrary system files, write/overwrite system configuration.
* **Suggestion:**
  - Canonicalize all paths after resolution
  - Verify final path starts with allowed workspace directories
  - Reject paths containing `..` components

### [Severity: Medium] Writable Roots Not Validated
* **Location:** `/fabric-sandbox/src/landlock.rs:37-54`
* **The Scenario:** `writable_roots` array accepted without validation. Malicious configuration could specify `/` or sensitive directories.
* **The Risk:** Sandbox provides false sense of security while allowing writes everywhere.
* **Suggestion:**
  - Validate writable roots against blocklist
  - Require roots to be under user's home or project directory

---

## 3. Credential Exposure Risks

### [Severity: Critical] Plaintext Auth Storage on Disk
* **Location:** `/fabric-login/src/lib.rs:140-157`
* **The Scenario:** `save_to_file()` writes JSON containing API keys and OAuth tokens in plaintext:
```rust
let json = serde_json::to_string_pretty(data)?;
std::fs::write(&path, json)?;
```
* **The Risk:** Any process, backup system, or user with file access can read credentials. Keys visible in `~/.fabric/auth.json`.
* **Suggestion:**
  - Use system keyring exclusively (already implemented as alternative)
  - If file storage needed, encrypt with key from keyring
  - Zero memory after use

### [Severity: Critical] FileSecretStore Stores Secrets in Plaintext
* **Location:** `/fabric-core/src/secrets.rs:146-170`
* **The Scenario:** `FileSecretStore.save()` serializes the `StoredSecret` struct which includes the raw secret value:
```rust
struct StoredSecret {
    value: String,  // The actual secret!
```
* **The Risk:** Any secrets stored via this mechanism are exposed in filesystem.
* **Suggestion:**
  - Remove FileSecretStore or implement encryption
  - Use OS secure enclave for secret storage

### [Severity: High] API Keys in Error Messages
* **Location:** Various error handling paths
* **The Scenario:** When API calls fail, error messages may include the request URL with embedded API key (for some providers).
* **The Risk:** Credentials leaked to logs, error displays, or crash reports.
* **Suggestion:**
  - Implement credential redaction in error formatting
  - Never include full URLs in user-facing errors

### [Severity: Medium] Credentials Persist After Logout
* **Location:** `/fabric-login/src/lib.rs:91-98`
* **The Scenario:** `delete_auth()` removes file/keyring entry but doesn't zero memory or handle partial failures.
* **The Risk:** Credentials may remain in memory or backup files after logout.
* **Suggestion:**
  - Explicitly zero sensitive memory
  - Verify deletion succeeded

---

## 4. API Key/Secret Handling

### [Severity: High] API Key Validation is Minimal
* **Location:** `/fabric-core/src/auth.rs:434-441`
* **The Scenario:** `validate_api_key_format()` only checks prefix and length:
```rust
match provider {
    "openai" => key.starts_with("sk-") && key.len() > 20,
    "anthropic" => key.starts_with("sk-ant-") && key.len() > 20,
```
* **The Risk:** Invalid keys accepted, leading to confusing errors later. Typos not caught early.
* **Suggestion:**
  - Implement checksum validation where providers support it
  - Test key validity with lightweight API call

### [Severity: Medium] Environment Variables Not Cleared
* **Location:** `/fabric-process-hardening/src/lib.rs:89-113`
* **The Scenario:** Process hardening clears LD_*/DYLD_* but API keys in environment (OPENAI_API_KEY, etc.) remain.
* **The Risk:** Keys visible to child processes, ptrace attackers, or `/proc/*/environ`.
* **Suggestion:**
  - Read API keys from env, store securely, then clear env vars
  - Use process isolation for LLM calls

### [Severity: Medium] Secret Debug Representation Leaks Type
* **Location:** `/fabric-core/src/secrets.rs:75-82`
* **The Scenario:** Debug trait implementation shows metadata including secret type:
```rust
impl std::fmt::Debug for SecretValue {
    fn fmt(...) {
        .field("value", &"[REDACTED]")
        .field("metadata", &self.metadata)  // Type visible!
```
* **The Risk:** Debugging reveals `SecretType::ApiKey` vs `SecretType::Password`, aiding targeted attacks.
* **Suggestion:**
  - Redact metadata in debug output as well
  - Consider separate `debug` vs `log` traits

---

## 5. Sandbox Escape Possibilities

### [Severity: Critical] LocalShellHandler Bypasses Sandbox
* **Location:** `/fabric-core/src/tools/handlers/local_shell.rs:7`
* **The Scenario:** Comment explicitly states: "NOTE: Fabric uses DangerFullAccess by default"
* **The Risk:** All sandbox infrastructure (Landlock, Seatbelt, seccomp) is bypassed. Commands run with full user privileges.
* **Suggestion:**
  - Enable sandbox by default
  - Require explicit opt-out flag
  - Document security implications

### [Severity: High] Seatbelt Allows Unrestricted Exec
* **Location:** `/fabric-sandbox/src/seatbelt.rs:21-28`
* **The Scenario:** macOS sandbox profile allows `process-exec` without path restrictions:
```rust
(allow process-fork)
(allow process-exec)
```
* **The Risk:** Sandboxed process can spawn arbitrary executables that inherit different permissions.
* **Suggestion:**
  - Restrict exec to specific paths
  - Use `(allow process-exec (path "/bin/*"))`

### [Severity: High] Seccomp Filter Has Intentional Gaps
* **Location:** `/fabric-sandbox/src/landlock.rs:92-93`
* **The Scenario:** Comment notes `recvfrom` is intentionally allowed for cargo/clippy compatibility:
```rust
// NOTE: allowing recvfrom allows some tools like: `cargo clippy`
// deny_syscall(libc::SYS_recvfrom);  // INTENTIONALLY NOT BLOCKED
```
* **The Risk:** Network data can still be received even with "network disabled" sandbox.
* **Suggestion:**
  - Document this limitation clearly
  - Consider separate "strict" mode without cargo compatibility

### [Severity: Medium] Windows Sandbox Not Implemented
* **Location:** `/fabric-sandbox/src/windows.rs`
* **The Scenario:** Windows users rely on sandbox but it's a stub.
* **The Risk:** False sense of security on Windows.
* **Suggestion:**
  - Implement Windows restricted token/Job Object sandbox
  - Or clearly error when sandbox requested on Windows

---

## 6. Input Validation Gaps

### [Severity: High] SSRF Protection Bypasses
* **Location:** `/fabric-core/src/tools/handlers/fetch_url.rs:43-76`
* **The Scenario:** Private IP detection uses string matching:
```rust
if url_lower.contains("localhost")
    || url_lower.contains("127.0.0.1")
```
* **The Risk:** Bypasses include:
  - `http://127.0.0.1.evil.com/`
  - `http://[::ffff:127.0.0.1]/`
  - `http://0x7f000001/` (hex)
  - `http://2130706433/` (decimal)
  - DNS rebinding
* **Suggestion:**
  - Parse URL properly
  - Resolve DNS and validate IP address
  - Follow redirects with validation
  - Consider allowlist approach

### [Severity: Medium] No Content-Type Validation on FetchUrl
* **Location:** `/fabric-core/src/tools/handlers/fetch_url.rs:30-41`
* **The Scenario:** FetchUrl reads response as text regardless of Content-Type.
* **The Risk:** Binary content corruption, potential for parsing exploits.
* **Suggestion:**
  - Check Content-Type header
  - Reject or handle binary content appropriately

### [Severity: Medium] Provider Name Not Validated
* **Location:** `/fabric-core/src/auth.rs:183-190`
* **The Scenario:** Provider names used as keys and potentially in file paths without validation.
* **The Risk:** Path traversal via provider name like `../../etc`.
* **Suggestion:**
  - Validate against allowlist of known providers
  - Or enforce alphanumeric-only pattern

---

## 7. Unsafe Code Blocks

### [Severity: Low] unsafe env::remove_var Usage
* **Location:** `/fabric-process-hardening/src/lib.rs:99-113`
* **The Scenario:** Process hardening removes environment variables:
```rust
unsafe {
    std::env::remove_var(key);
}
```
* **The Risk:** Technically sound but marked unsafe in recent Rust due to potential data races in multi-threaded programs.
* **Suggestion:**
  - Ensure this runs before other threads start
  - Document threading requirements

### [Severity: Low] No unsafe Blocks in Core Logic
* **Location:** General observation
* **The Scenario:** Codebase generally avoids unsafe code.
* **The Risk:** Minimal - good security practice.
* **Suggestion:** Continue avoiding unsafe where possible.

---

## 8. Summary Matrix

| Vulnerability | Severity | Exploitability | Impact | Fix Priority |
|--------------|----------|----------------|--------|--------------|
| LocalShellHandler no sandbox | Critical | Easy | System compromise | Immediate |
| Plaintext auth file | Critical | Easy | Credential theft | Immediate |
| SSRF bypasses | Critical | Medium | Network access | Immediate |
| FileSecretStore plaintext | Critical | Easy | Secret exposure | Immediate |
| Shell command injection | High | Medium | Code execution | High |
| Path traversal | High | Medium | Data access | High |
| Seatbelt exec unrestricted | High | Medium | Sandbox escape | High |
| Git bypass via nested exec | Medium | Hard | Unintended operations | Medium |
| Windows sandbox missing | Medium | N/A | False security | Medium |
| API key in errors | Medium | Easy | Credential leak | Medium |
