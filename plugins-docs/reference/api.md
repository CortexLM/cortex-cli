# Plugin API Reference

The Plugin API provides host functions that plugins can call to interact with Cortex.

## Overview

Host functions are imported into your WASM module:

```rust
#[link(wasm_import_module = "cortex")]
extern "C" {
    fn log(level: i32, msg_ptr: i32, msg_len: i32);
    // ... other functions
}
```

## File System API

Requires `filesystem` capability and appropriate permissions.

### read_file

Read file contents.

```rust
async fn read_file(path: &str) -> Result<String>
```

**Example:**
```rust
let content = api.read_file("src/main.rs").await?;
```

### write_file

Write content to a file.

```rust
async fn write_file(path: &str, content: &str) -> Result<()>
```

**Example:**
```rust
api.write_file("output/result.txt", "Hello, World!").await?;
```

### file_exists

Check if a file exists.

```rust
async fn file_exists(path: &str) -> Result<bool>
```

**Example:**
```rust
if api.file_exists("config.toml").await? {
    // File exists
}
```

### list_dir

List directory contents.

```rust
async fn list_dir(path: &str) -> Result<Vec<String>>
```

**Example:**
```rust
let files = api.list_dir("src").await?;
for file in files {
    println!("{}", file);
}
```

### create_dir

Create a directory.

```rust
async fn create_dir(path: &str) -> Result<()>
```

**Example:**
```rust
api.create_dir("output/reports").await?;
```

### delete_file

Delete a file.

```rust
async fn delete_file(path: &str) -> Result<()>
```

**Example:**
```rust
api.delete_file("temp/cache.json").await?;
```

---

## Shell API

Requires `shell` capability and `execute` permission.

### execute

Execute a shell command.

```rust
async fn execute(command: &[String]) -> Result<CommandResult>
```

**CommandResult:**
```rust
struct CommandResult {
    exit_code: i32,
    stdout: String,
    stderr: String,
    success: bool,
}
```

**Example:**
```rust
let result = api.execute(&["cargo", "build"]).await?;
if result.success {
    println!("Build output: {}", result.stdout);
} else {
    eprintln!("Build failed: {}", result.stderr);
}
```

---

## Network API

Requires `network` capability and domain permissions.

### http_request

Make an HTTP request.

```rust
async fn http_request(request: HttpRequest) -> Result<HttpResponse>
```

**HttpRequest:**
```rust
struct HttpRequest {
    url: String,
    method: String,  // GET, POST, PUT, DELETE, PATCH, HEAD
    headers: HashMap<String, String>,
    body: Option<String>,
    timeout_ms: u64,
}
```

**HttpResponse:**
```rust
struct HttpResponse {
    status: u16,
    headers: HashMap<String, String>,
    body: String,
}
```

**Example:**
```rust
let request = HttpRequest {
    url: "https://api.github.com/user".to_string(),
    method: "GET".to_string(),
    headers: [("Authorization".to_string(), "token xyz".to_string())].into(),
    body: None,
    timeout_ms: 30000,
};

let response = api.http_request(request).await?;
if response.status == 200 {
    let user: User = serde_json::from_str(&response.body)?;
}
```

---

## Logging API

Always available.

### log

Log a message.

```rust
fn log(level: LogLevel, message: &str)
```

**Log Levels:**

| Level | Value | Description |
|-------|-------|-------------|
| `Trace` | 0 | Detailed debug info |
| `Debug` | 1 | Debug information |
| `Info` | 2 | General information |
| `Warn` | 3 | Warnings |
| `Error` | 4 | Errors |

**WASM Example:**
```rust
#[link(wasm_import_module = "cortex")]
extern "C" {
    fn log(level: i32, msg_ptr: i32, msg_len: i32);
}

fn log_info(msg: &str) {
    unsafe {
        log(2, msg.as_ptr() as i32, msg.len() as i32);
    }
}

fn log_error(msg: &str) {
    unsafe {
        log(4, msg.as_ptr() as i32, msg.len() as i32);
    }
}
```

---

## Configuration API

Requires `config` capability and optionally `config` permission.

### get_config

Get a configuration value.

```rust
async fn get_config(key: &str) -> Option<serde_json::Value>
```

**Example:**
```rust
if let Some(value) = api.get_config("api_key").await {
    let key: String = serde_json::from_value(value)?;
}
```

### set_config

Set a configuration value.

```rust
async fn set_config(key: &str, value: serde_json::Value) -> Result<()>
```

**Example:**
```rust
api.set_config("last_run", serde_json::json!(chrono::Utc::now())).await?;
```

---

## Storage API

Plugin-specific persistent storage. Always available.

### storage_get

Get a stored value.

```rust
async fn storage_get(key: &str) -> Option<serde_json::Value>
```

**Example:**
```rust
if let Some(data) = api.storage_get("cache").await {
    let cache: MyCache = serde_json::from_value(data)?;
}
```

### storage_set

Set a stored value.

```rust
async fn storage_set(key: &str, value: serde_json::Value) -> Result<()>
```

**Example:**
```rust
api.storage_set("cache", serde_json::to_value(&my_cache)?).await?;
```

### storage_delete

Delete a stored value.

```rust
async fn storage_delete(key: &str) -> Result<()>
```

**Example:**
```rust
api.storage_delete("old_cache").await?;
```

---

## UI API

### show_notification

Show a notification. Requires `notifications` permission.

```rust
async fn show_notification(title: &str, message: &str) -> Result<()>
```

**Example:**
```rust
api.show_notification("Build Complete", "Your project built successfully").await?;
```

### copy_to_clipboard

Copy text to clipboard. Requires `clipboard` permission.

```rust
async fn copy_to_clipboard(text: &str) -> Result<()>
```

**Example:**
```rust
api.copy_to_clipboard("Text to copy").await?;
```

---

## Plugin Context

Context passed to command and hook handlers.

```rust
struct PluginContext {
    session_id: Option<String>,
    message_id: Option<String>,
    cwd: PathBuf,
    agent: Option<String>,
    model: Option<String>,
    plugin_id: Option<String>,
    extra: HashMap<String, serde_json::Value>,
}
```

**Fields:**

| Field | Description |
|-------|-------------|
| `session_id` | Current session ID |
| `message_id` | Current message ID |
| `cwd` | Working directory |
| `agent` | Current agent name |
| `model` | Current model name |
| `plugin_id` | Your plugin's ID |
| `extra` | Additional data |

---

## Error Handling

API functions return `Result` types. Common errors:

| Error | Cause |
|-------|-------|
| `PermissionDenied` | Missing required permission |
| `NotFound` | Resource doesn't exist |
| `ExecutionError` | Operation failed |
| `Timeout` | Operation timed out |

**Example:**
```rust
match api.read_file("missing.txt").await {
    Ok(content) => println!("{}", content),
    Err(PluginError::PermissionDenied(msg)) => {
        log_error(&format!("Permission denied: {}", msg));
    }
    Err(e) => {
        log_error(&format!("Error: {}", e));
    }
}
```

---

## API Availability

| API | Capability | Permission |
|-----|------------|------------|
| File System | `filesystem` | `read_file`, `write_file` |
| Shell | `shell` | `execute` |
| Network | `network` | `network` |
| Logging | - | - |
| Config | `config` | `config` (optional) |
| Storage | - | - |
| Notifications | - | `notifications` |
| Clipboard | - | `clipboard` |

## Next Steps

- [Configuration Reference](configuration.md) - System configuration
- [CLI Commands](cli-commands.md) - Plugin management
- [Development Guide](../guides/development.md) - Build plugins
