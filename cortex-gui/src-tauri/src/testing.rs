//! Testing module - Test discovery and execution for various frameworks
//!
//! Supports: Jest, Vitest, Mocha, Pytest, Cargo test
//!
//! Features:
//! - Test discovery and execution
//! - Watch mode with file change detection
//! - Code coverage with LCOV/Istanbul parsing

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager};
use tokio::fs;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command as TokioCommand;
use tokio::sync::mpsc;
use uuid::Uuid;

/// Test framework types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TestFramework {
    Jest,
    Vitest,
    Mocha,
    Pytest,
    Cargo,
    Unknown,
}

/// A discovered test item
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestItem {
    pub id: String,
    pub label: String,
    pub file_path: Option<String>,
    pub line: Option<u32>,
    pub children: Vec<TestItem>,
    pub kind: TestItemKind,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestItemKind {
    File,
    Suite,
    Test,
}

/// Test run result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestRunResult {
    pub test_id: String,
    pub status: TestStatus,
    pub duration_ms: Option<u64>,
    pub message: Option<String>,
    pub stack_trace: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TestStatus {
    Passed,
    Failed,
    Skipped,
    Running,
    Pending,
}

/// Framework detection result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameworkDetection {
    pub framework: TestFramework,
    pub config_file: Option<String>,
}

/// Detect the test framework used in a project
#[tauri::command]
pub async fn testing_detect_framework(project_path: String) -> Result<FrameworkDetection, String> {
    let path = PathBuf::from(&project_path);

    // Check for package.json (JS/TS projects)
    let package_json_path = path.join("package.json");
    if package_json_path.exists() {
        if let Ok(content) = fs::read_to_string(&package_json_path).await {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                let deps = json
                    .get("dependencies")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);
                let dev_deps = json
                    .get("devDependencies")
                    .cloned()
                    .unwrap_or(serde_json::Value::Null);

                // Check for Vitest
                if dev_deps.get("vitest").is_some() || deps.get("vitest").is_some() {
                    let config = find_config_file(
                        &path,
                        &["vitest.config.ts", "vitest.config.js", "vite.config.ts"],
                    )
                    .await;
                    return Ok(FrameworkDetection {
                        framework: TestFramework::Vitest,
                        config_file: config,
                    });
                }

                // Check for Jest
                if dev_deps.get("jest").is_some() || deps.get("jest").is_some() {
                    let config = find_config_file(
                        &path,
                        &["jest.config.js", "jest.config.ts", "jest.config.json"],
                    )
                    .await;
                    return Ok(FrameworkDetection {
                        framework: TestFramework::Jest,
                        config_file: config,
                    });
                }

                // Check for Mocha
                if dev_deps.get("mocha").is_some() || deps.get("mocha").is_some() {
                    let config =
                        find_config_file(&path, &[".mocharc.json", ".mocharc.js", ".mocharc.yml"])
                            .await;
                    return Ok(FrameworkDetection {
                        framework: TestFramework::Mocha,
                        config_file: config,
                    });
                }
            }
        }
    }

    // Check for Cargo.toml (Rust projects)
    if path.join("Cargo.toml").exists() {
        return Ok(FrameworkDetection {
            framework: TestFramework::Cargo,
            config_file: Some("Cargo.toml".to_string()),
        });
    }

    // Check for pytest (Python projects)
    let pytest_configs = ["pytest.ini", "pyproject.toml", "setup.cfg", "conftest.py"];
    for config in pytest_configs {
        if path.join(config).exists() {
            return Ok(FrameworkDetection {
                framework: TestFramework::Pytest,
                config_file: Some(config.to_string()),
            });
        }
    }

    Ok(FrameworkDetection {
        framework: TestFramework::Unknown,
        config_file: None,
    })
}

/// Find a config file from candidates
async fn find_config_file(base_path: &PathBuf, candidates: &[&str]) -> Option<String> {
    for candidate in candidates {
        if base_path.join(candidate).exists() {
            return Some(candidate.to_string());
        }
    }
    None
}

/// Discover tests in a project
#[tauri::command]
pub async fn testing_discover(
    project_path: String,
    framework: String,
    patterns: Vec<String>,
) -> Result<serde_json::Value, String> {
    let path = PathBuf::from(&project_path);
    let framework = match framework.to_lowercase().as_str() {
        "jest" => TestFramework::Jest,
        "vitest" => TestFramework::Vitest,
        "mocha" => TestFramework::Mocha,
        "pytest" => TestFramework::Pytest,
        "cargo" => TestFramework::Cargo,
        _ => TestFramework::Unknown,
    };

    let tests = match framework {
        TestFramework::Jest | TestFramework::Vitest => discover_js_tests(&path, &patterns).await?,
        TestFramework::Cargo => discover_cargo_tests(&path).await?,
        TestFramework::Pytest => discover_pytest_tests(&path).await?,
        _ => vec![],
    };

    Ok(serde_json::json!({ "tests": tests }))
}

/// Discover JavaScript/TypeScript tests by scanning files
async fn discover_js_tests(path: &PathBuf, patterns: &[String]) -> Result<Vec<TestItem>, String> {
    let mut tests = Vec::new();

    // Default patterns if none provided
    let default_patterns = vec![
        "**/*.test.ts".to_string(),
        "**/*.test.tsx".to_string(),
        "**/*.test.js".to_string(),
        "**/*.test.jsx".to_string(),
        "**/*.spec.ts".to_string(),
        "**/*.spec.tsx".to_string(),
        "**/*.spec.js".to_string(),
        "**/*.spec.jsx".to_string(),
    ];

    let patterns_to_use = if patterns.is_empty() {
        &default_patterns
    } else {
        patterns
    };

    // Use glob to find test files
    for pattern in patterns_to_use {
        let full_pattern = path.join(pattern);
        if let Some(pattern_str) = full_pattern.to_str() {
            if let Ok(entries) = glob::glob(pattern_str) {
                for entry in entries.flatten() {
                    let relative_path = entry.strip_prefix(path).unwrap_or(&entry);
                    let file_name = entry
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("unknown");

                    tests.push(TestItem {
                        id: relative_path.to_string_lossy().to_string(),
                        label: file_name.to_string(),
                        file_path: Some(entry.to_string_lossy().to_string()),
                        line: None,
                        children: vec![],
                        kind: TestItemKind::File,
                    });
                }
            }
        }
    }

    Ok(tests)
}

/// Discover Rust tests using cargo test --list
async fn discover_cargo_tests(path: &PathBuf) -> Result<Vec<TestItem>, String> {
    let output = crate::process_utils::async_command("cargo")
        .args(["test", "--", "--list"])
        .current_dir(path)
        .output()
        .await
        .map_err(|e| format!("Failed to run cargo test --list: {}", e))?;

    if !output.status.success() {
        return Ok(vec![]);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tests = Vec::new();

    for line in stdout.lines() {
        let line = line.trim();
        if line.ends_with(": test") {
            let test_name = line.trim_end_matches(": test").to_string();
            tests.push(TestItem {
                id: test_name.clone(),
                label: test_name
                    .split("::")
                    .last()
                    .unwrap_or(&test_name)
                    .to_string(),
                file_path: None,
                line: None,
                children: vec![],
                kind: TestItemKind::Test,
            });
        }
    }

    Ok(tests)
}

/// Discover Python tests using pytest --collect-only
async fn discover_pytest_tests(path: &PathBuf) -> Result<Vec<TestItem>, String> {
    let output = crate::process_utils::async_command("pytest")
        .args(["--collect-only", "-q"])
        .current_dir(path)
        .output()
        .await
        .map_err(|e| format!("Failed to run pytest --collect-only: {}", e))?;

    if !output.status.success() {
        return Ok(vec![]);
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tests = Vec::new();

    for line in stdout.lines() {
        let line = line.trim();
        if line.contains("::") && !line.starts_with("=") && !line.starts_with("-") {
            tests.push(TestItem {
                id: line.to_string(),
                label: line.split("::").last().unwrap_or(line).to_string(),
                file_path: line.split("::").next().map(|s| s.to_string()),
                line: None,
                children: vec![],
                kind: TestItemKind::Test,
            });
        }
    }

    Ok(tests)
}

/// Run tests with the specified framework
#[tauri::command]
pub async fn testing_run(
    project_path: String,
    framework: String,
    test_ids: Vec<String>,
    _coverage: bool,
) -> Result<serde_json::Value, String> {
    let path = PathBuf::from(&project_path);

    let (command, args) = match framework.to_lowercase().as_str() {
        "jest" => ("npx", vec!["jest".to_string(), "--json".to_string()]),
        "vitest" => (
            "npx",
            vec![
                "vitest".to_string(),
                "run".to_string(),
                "--reporter=json".to_string(),
            ],
        ),
        "mocha" => (
            "npx",
            vec![
                "mocha".to_string(),
                "--reporter".to_string(),
                "json".to_string(),
            ],
        ),
        "pytest" => ("pytest", vec!["--tb=short".to_string(), "-v".to_string()]),
        "cargo" => {
            let mut args = vec!["test".to_string()];
            if !test_ids.is_empty() {
                args.extend(test_ids.iter().cloned());
            }
            args.push("--".to_string());
            args.push("--nocapture".to_string());
            ("cargo", args)
        }
        _ => return Err("Unknown framework".to_string()),
    };

    let output = crate::process_utils::async_command(command)
        .args(&args)
        .current_dir(&path)
        .output()
        .await
        .map_err(|e| format!("Failed to run tests: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    Ok(serde_json::json!({
        "success": output.status.success(),
        "stdout": stdout,
        "stderr": stderr,
        "exit_code": output.status.code()
    }))
}

/// Glob files in a directory matching patterns
#[tauri::command]
pub async fn glob_files(
    base_path: String,
    patterns: Vec<String>,
    ignore_patterns: Option<Vec<String>>,
) -> Result<Vec<String>, String> {
    let base = PathBuf::from(&base_path);
    let mut results = Vec::new();

    let ignore = ignore_patterns.unwrap_or_default();

    for pattern in patterns {
        let full_pattern = base.join(&pattern);
        if let Some(pattern_str) = full_pattern.to_str() {
            if let Ok(entries) = glob::glob(pattern_str) {
                for entry in entries.flatten() {
                    let path_str = entry.to_string_lossy().to_string();

                    // Check if path matches any ignore pattern
                    let should_ignore = ignore.iter().any(|ig| {
                        path_str.contains(ig)
                            || entry
                                .file_name()
                                .and_then(|n| n.to_str())
                                .map(|n| n.contains(ig))
                                .unwrap_or(false)
                    });

                    if !should_ignore {
                        results.push(path_str);
                    }
                }
            }
        }
    }

    Ok(results)
}

// ============================================================================
// Watch Mode Types
// ============================================================================

/// State for managing test watchers
pub struct TestWatcherState {
    watchers: Mutex<HashMap<String, WatcherHandle>>,
}

impl TestWatcherState {
    pub fn new() -> Self {
        Self {
            watchers: Mutex::new(HashMap::new()),
        }
    }

    /// Stop all test watchers (for cleanup on exit)
    pub fn stop_all(&self) -> Result<u32, String> {
        let mut watchers = self
            .watchers
            .lock()
            .map_err(|e| format!("Lock error: {}", e))?;
        let count = watchers.len() as u32;

        for (id, handle) in watchers.drain() {
            let _ = handle.shutdown_tx.try_send(());
            tracing::info!("Test watcher {} stopped", id);
        }

        Ok(count)
    }
}

struct WatcherHandle {
    shutdown_tx: mpsc::Sender<()>,
}

/// Coverage report structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageReport {
    pub files: Vec<FileCoverage>,
    pub summary: CoverageSummary,
}

/// Coverage data for a single file
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileCoverage {
    pub path: String,
    pub lines: Vec<LineCoverage>,
    pub line_rate: f64,
    pub branch_rate: f64,
    pub functions_hit: u32,
    pub functions_total: u32,
}

/// Line-level coverage data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineCoverage {
    pub line: u32,
    pub hits: u32,
    pub branch_coverage: Option<BranchCoverage>,
}

/// Branch coverage for a line
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchCoverage {
    pub covered: u32,
    pub total: u32,
}

/// Summary of coverage across all files
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageSummary {
    pub lines_total: u32,
    pub lines_covered: u32,
    pub lines_percentage: f64,
    pub branches_total: u32,
    pub branches_covered: u32,
    pub branches_percentage: f64,
    pub functions_total: u32,
    pub functions_covered: u32,
    pub functions_percentage: f64,
}

// ============================================================================
// Watch Mode Commands
// ============================================================================

/// Start watching for test file changes and auto-run tests
#[tauri::command]
pub async fn testing_watch(
    path: String,
    framework: String,
    pattern: Option<String>,
    app: AppHandle,
) -> Result<String, String> {
    let watcher_id = Uuid::new_v4().to_string();
    let path_buf = PathBuf::from(&path);

    // Validate path exists
    if !path_buf.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    // Create shutdown channel
    let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);

    // Get the watcher state
    let watcher_state = app.try_state::<TestWatcherState>();

    // Store watcher handle
    if let Some(state) = watcher_state {
        let mut watchers = state
            .watchers
            .lock()
            .map_err(|e| format!("Lock error: {}", e))?;
        watchers.insert(watcher_id.clone(), WatcherHandle { shutdown_tx });
    }

    let watcher_id_clone = watcher_id.clone();
    let app_clone = app.clone();
    let framework_clone = framework.clone();
    let path_clone = path.clone();

    // Spawn watcher task
    tokio::spawn(async move {
        // Determine test file patterns based on framework
        let test_patterns = match framework_clone.to_lowercase().as_str() {
            "jest" | "vitest" => vec![
                "**/*.test.ts",
                "**/*.test.tsx",
                "**/*.test.js",
                "**/*.test.jsx",
                "**/*.spec.ts",
                "**/*.spec.tsx",
                "**/*.spec.js",
                "**/*.spec.jsx",
            ],
            "mocha" => vec![
                "**/*.test.js",
                "**/*.test.ts",
                "**/test/**/*.js",
                "**/test/**/*.ts",
            ],
            "pytest" => vec!["**/test_*.py", "**/*_test.py", "**/tests/**/*.py"],
            "cargo" => vec!["**/tests/**/*.rs", "**/*_test.rs", "**/src/**/*.rs"],
            _ => vec!["**/*.test.*", "**/*.spec.*"],
        };

        let pattern_to_use = pattern.unwrap_or_else(|| test_patterns.join(","));

        // Emit watch started event
        let _ = app_clone.emit(
            "testing:watch-started",
            serde_json::json!({
                "watcher_id": watcher_id_clone,
                "path": path_clone,
                "framework": framework_clone,
                "patterns": pattern_to_use,
            }),
        );

        // Use notify crate for file watching
        use notify::{Config, Event, RecommendedWatcher, RecursiveMode, Watcher};
        use std::sync::mpsc as std_mpsc;
        use std::time::Duration;

        let (tx, rx) = std_mpsc::channel();

        let mut watcher = match RecommendedWatcher::new(
            move |res: Result<Event, notify::Error>| {
                if let Ok(event) = res {
                    let _ = tx.send(event);
                }
            },
            Config::default().with_poll_interval(Duration::from_secs(1)),
        ) {
            Ok(w) => w,
            Err(e) => {
                let _ = app_clone.emit(
                    "testing:watch-error",
                    serde_json::json!({
                        "watcher_id": watcher_id_clone,
                        "error": format!("Failed to create watcher: {}", e),
                    }),
                );
                return;
            }
        };

        if let Err(e) = watcher.watch(std::path::Path::new(&path_clone), RecursiveMode::Recursive) {
            let _ = app_clone.emit(
                "testing:watch-error",
                serde_json::json!({
                    "watcher_id": watcher_id_clone,
                    "error": format!("Failed to watch path: {}", e),
                }),
            );
            return;
        }

        let mut last_run = std::time::Instant::now();
        let debounce_duration = Duration::from_millis(500);

        loop {
            tokio::select! {
                _ = shutdown_rx.recv() => {
                    // Shutdown requested
                    let _ = app_clone.emit("testing:watch-stopped", serde_json::json!({
                        "watcher_id": watcher_id_clone,
                    }));
                    break;
                }
                _ = tokio::time::sleep(Duration::from_millis(100)) => {
                    // Check for file events
                    while let Ok(event) = rx.try_recv() {
                        // Check if the changed file matches our patterns
                        let paths: Vec<String> = event.paths.iter()
                            .filter_map(|p| p.to_str().map(|s| s.to_string()))
                            .collect();

                        if paths.is_empty() {
                            continue;
                        }

                        // Debounce - don't run tests too frequently
                        if last_run.elapsed() < debounce_duration {
                            continue;
                        }
                        last_run = std::time::Instant::now();

                        // Emit file changed event
                        let _ = app_clone.emit("testing:file-changed", serde_json::json!({
                            "watcher_id": watcher_id_clone,
                            "paths": paths,
                            "event_kind": format!("{:?}", event.kind),
                        }));

                        // Auto-run tests for the changed files
                        let test_paths: Vec<String> = paths.iter()
                            .filter(|p| {
                                let p_lower = p.to_lowercase();
                                p_lower.contains(".test.") ||
                                p_lower.contains(".spec.") ||
                                p_lower.contains("_test.") ||
                                p_lower.starts_with("test_")
                            })
                            .cloned()
                            .collect();

                        if !test_paths.is_empty() {
                            // Emit event to trigger test run
                            let _ = app_clone.emit("testing:auto-run", serde_json::json!({
                                "watcher_id": watcher_id_clone,
                                "test_files": test_paths,
                                "framework": framework_clone,
                            }));
                        }
                    }
                }
            }
        }
    });

    // Emit success response
    let _ = app.emit(
        "testing:watch-created",
        serde_json::json!({
            "watcher_id": watcher_id,
            "path": path,
            "framework": framework,
        }),
    );

    Ok(watcher_id)
}

/// Stop a test watcher
#[tauri::command]
pub fn testing_stop_watch(watcher_id: String, app: AppHandle) -> Result<(), String> {
    let watcher_state = app
        .try_state::<TestWatcherState>()
        .ok_or("TestWatcherState not available")?;

    let mut watchers = watcher_state
        .watchers
        .lock()
        .map_err(|e| format!("Lock error: {}", e))?;

    if let Some(handle) = watchers.remove(&watcher_id) {
        // Send shutdown signal using try_send (non-blocking)
        let _ = handle.shutdown_tx.try_send(());
        Ok(())
    } else {
        Err(format!("Watcher not found: {}", watcher_id))
    }
}

/// Stop all test watchers
#[tauri::command]
pub fn testing_stop_all_watchers(app: AppHandle) -> Result<u32, String> {
    let watcher_state = app
        .try_state::<TestWatcherState>()
        .ok_or("TestWatcherState not available")?;

    let mut watchers = watcher_state
        .watchers
        .lock()
        .map_err(|e| format!("Lock error: {}", e))?;

    let count = watchers.len() as u32;

    // Send shutdown signals using try_send (non-blocking)
    for (_, handle) in watchers.drain() {
        let _ = handle.shutdown_tx.try_send(());
    }

    Ok(count)
}

/// Stop a running test process by terminal ID
///
/// This command is used by the frontend to stop tests that were
/// launched in a terminal. It sends an interrupt signal (SIGINT)
/// to terminate the test process gracefully.
#[tauri::command]
pub async fn testing_stop(terminal_id: String, app: AppHandle) -> Result<(), String> {
    // Use the terminal state to send interrupt to the test process
    let terminal_state = app
        .try_state::<crate::terminal::TerminalState>()
        .ok_or("TerminalState not available")?;

    terminal_state
        .send_interrupt(&terminal_id)
        .map_err(|e| format!("Failed to stop tests: {}", e))?;

    tracing::info!("Sent interrupt to terminal {} to stop tests", terminal_id);
    Ok(())
}

// ============================================================================
// Coverage Commands
// ============================================================================

/// Run tests with coverage and return parsed coverage report
#[tauri::command]
pub async fn testing_coverage(
    path: String,
    framework: String,
    test_pattern: Option<String>,
) -> Result<CoverageReport, String> {
    let path_buf = PathBuf::from(&path);

    // Build coverage command based on framework
    let (command, args, coverage_path) = match framework.to_lowercase().as_str() {
        "jest" => {
            let mut args = vec![
                "jest".to_string(),
                "--coverage".to_string(),
                "--coverageReporters=json".to_string(),
                "--coverageDirectory=coverage".to_string(),
            ];
            if let Some(pattern) = &test_pattern {
                args.push(format!("--testPathPattern={}", pattern));
            }
            ("npx", args, path_buf.join("coverage/coverage-final.json"))
        }
        "vitest" => {
            let mut args = vec![
                "vitest".to_string(),
                "run".to_string(),
                "--coverage".to_string(),
                "--coverage.reporter=json".to_string(),
            ];
            if let Some(pattern) = &test_pattern {
                args.push(format!("--testNamePattern={}", pattern));
            }
            ("npx", args, path_buf.join("coverage/coverage-final.json"))
        }
        "pytest" => {
            let mut args = vec![
                "--cov".to_string(),
                "--cov-report=json:coverage/coverage.json".to_string(),
            ];
            if let Some(pattern) = &test_pattern {
                args.push("-k".to_string());
                args.push(pattern.clone());
            }
            ("pytest", args, path_buf.join("coverage/coverage.json"))
        }
        "cargo" => {
            // cargo-llvm-cov or cargo-tarpaulin
            let mut args = vec![
                "llvm-cov".to_string(),
                "--json".to_string(),
                "--output-path".to_string(),
                "coverage/coverage.json".to_string(),
            ];
            if let Some(pattern) = &test_pattern {
                args.push("--".to_string());
                args.push(pattern.clone());
            }
            ("cargo", args, path_buf.join("coverage/coverage.json"))
        }
        _ => return Err(format!("Unsupported framework for coverage: {}", framework)),
    };

    // Run coverage command
    let output = crate::process_utils::async_command(command)
        .args(&args)
        .current_dir(&path_buf)
        .output()
        .await
        .map_err(|e| format!("Failed to run coverage command: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Don't fail on test failures - coverage should still be available
        if !coverage_path.exists() {
            return Err(format!("Coverage command failed: {}", stderr));
        }
    }

    // Try to read and parse coverage file
    if coverage_path.exists() {
        let content = fs::read_to_string(&coverage_path)
            .await
            .map_err(|e| format!("Failed to read coverage file: {}", e))?;

        parse_coverage_json(&content, &framework)
    } else {
        // Try LCOV format as fallback
        let lcov_path = path_buf.join("coverage/lcov.info");
        if lcov_path.exists() {
            let content = fs::read_to_string(&lcov_path)
                .await
                .map_err(|e| format!("Failed to read lcov file: {}", e))?;
            parse_lcov_coverage(&content)
        } else {
            Err("No coverage file found after running tests".to_string())
        }
    }
}

/// Parse Istanbul/NYC JSON coverage format
fn parse_coverage_json(content: &str, framework: &str) -> Result<CoverageReport, String> {
    let json: serde_json::Value = serde_json::from_str(content)
        .map_err(|e| format!("Failed to parse coverage JSON: {}", e))?;

    let mut files = Vec::new();
    let mut total_lines = 0u32;
    let mut covered_lines = 0u32;
    let mut total_branches = 0u32;
    let mut covered_branches = 0u32;
    let mut total_functions = 0u32;
    let mut covered_functions = 0u32;

    // Handle different JSON formats
    let file_entries: HashMap<String, serde_json::Value> = if json.is_object() {
        // Istanbul format: { "path/to/file.js": { ... } }
        json.as_object()
            .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
            .unwrap_or_default()
    } else {
        return Err("Unexpected coverage JSON format".to_string());
    };

    for (file_path, file_data) in file_entries {
        if file_path == "total" {
            continue; // Skip summary entries
        }

        let mut lines = Vec::new();
        let mut file_lines_total = 0u32;
        let mut file_lines_covered = 0u32;
        let mut file_branches_total = 0u32;
        let mut file_branches_covered = 0u32;
        let mut file_functions_total = 0u32;
        let mut file_functions_covered = 0u32;

        // Parse statement/line coverage
        if let Some(stmt_map) = file_data.get("statementMap") {
            if let Some(s) = file_data.get("s") {
                if let (Some(stmt_obj), Some(s_obj)) = (stmt_map.as_object(), s.as_object()) {
                    for (id, location) in stmt_obj {
                        if let Some(start) = location
                            .get("start")
                            .and_then(|s| s.get("line"))
                            .and_then(|l| l.as_u64())
                        {
                            let hits = s_obj.get(id).and_then(|h| h.as_u64()).unwrap_or(0) as u32;

                            file_lines_total += 1;
                            if hits > 0 {
                                file_lines_covered += 1;
                            }

                            lines.push(LineCoverage {
                                line: start as u32,
                                hits,
                                branch_coverage: None,
                            });
                        }
                    }
                }
            }
        }

        // Parse branch coverage
        if let Some(branch_map) = file_data.get("branchMap") {
            if let Some(b) = file_data.get("b") {
                if let (Some(branch_obj), Some(b_obj)) = (branch_map.as_object(), b.as_object()) {
                    for (id, branch_info) in branch_obj {
                        if let Some(locations) =
                            branch_info.get("locations").and_then(|l| l.as_array())
                        {
                            if let Some(branch_hits) = b_obj.get(id).and_then(|h| h.as_array()) {
                                let total = locations.len() as u32;
                                let covered = branch_hits
                                    .iter()
                                    .filter(|h| h.as_u64().unwrap_or(0) > 0)
                                    .count() as u32;

                                file_branches_total += total;
                                file_branches_covered += covered;

                                // Add branch info to the line
                                if let Some(loc) = locations.first() {
                                    if let Some(line) = loc
                                        .get("start")
                                        .and_then(|s| s.get("line"))
                                        .and_then(|l| l.as_u64())
                                    {
                                        if let Some(line_cov) =
                                            lines.iter_mut().find(|l| l.line == line as u32)
                                        {
                                            line_cov.branch_coverage =
                                                Some(BranchCoverage { covered, total });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Parse function coverage
        if let Some(fn_map) = file_data.get("fnMap") {
            if let Some(f) = file_data.get("f") {
                if let (Some(_fn_obj), Some(f_obj)) = (fn_map.as_object(), f.as_object()) {
                    for (id, hits) in f_obj {
                        file_functions_total += 1;
                        if hits.as_u64().unwrap_or(0) > 0 {
                            file_functions_covered += 1;
                        }
                    }
                }
            }
        }

        // Sort lines by line number
        lines.sort_by_key(|l| l.line);

        // Calculate rates
        let line_rate = if file_lines_total > 0 {
            file_lines_covered as f64 / file_lines_total as f64
        } else {
            0.0
        };
        let branch_rate = if file_branches_total > 0 {
            file_branches_covered as f64 / file_branches_total as f64
        } else {
            0.0
        };

        files.push(FileCoverage {
            path: file_path,
            lines,
            line_rate,
            branch_rate,
            functions_hit: file_functions_covered,
            functions_total: file_functions_total,
        });

        total_lines += file_lines_total;
        covered_lines += file_lines_covered;
        total_branches += file_branches_total;
        covered_branches += file_branches_covered;
        total_functions += file_functions_total;
        covered_functions += file_functions_covered;
    }

    // Calculate summary percentages
    let lines_percentage = if total_lines > 0 {
        (covered_lines as f64 / total_lines as f64) * 100.0
    } else {
        0.0
    };
    let branches_percentage = if total_branches > 0 {
        (covered_branches as f64 / total_branches as f64) * 100.0
    } else {
        0.0
    };
    let functions_percentage = if total_functions > 0 {
        (covered_functions as f64 / total_functions as f64) * 100.0
    } else {
        0.0
    };

    Ok(CoverageReport {
        files,
        summary: CoverageSummary {
            lines_total: total_lines,
            lines_covered: covered_lines,
            lines_percentage,
            branches_total: total_branches,
            branches_covered: covered_branches,
            branches_percentage,
            functions_total: total_functions,
            functions_covered: covered_functions,
            functions_percentage,
        },
    })
}

/// Parse LCOV coverage format
fn parse_lcov_coverage(content: &str) -> Result<CoverageReport, String> {
    let mut files = Vec::new();
    let mut current_file: Option<String> = None;
    let mut current_lines: Vec<LineCoverage> = Vec::new();
    let mut current_branches: HashMap<u32, BranchCoverage> = HashMap::new();
    let mut current_functions_hit = 0u32;
    let mut current_functions_total = 0u32;

    let mut total_lines = 0u32;
    let mut covered_lines = 0u32;
    let mut total_branches = 0u32;
    let mut covered_branches = 0u32;
    let mut total_functions = 0u32;
    let mut covered_functions = 0u32;

    for line in content.lines() {
        let line = line.trim();

        if line.starts_with("SF:") {
            // Source file
            current_file = Some(line[3..].to_string());
            current_lines.clear();
            current_branches.clear();
            current_functions_hit = 0;
            current_functions_total = 0;
        } else if line.starts_with("DA:") {
            // Line data: DA:<line number>,<execution count>
            let parts: Vec<&str> = line[3..].split(',').collect();
            if parts.len() >= 2 {
                if let (Ok(line_num), Ok(hits)) = (parts[0].parse::<u32>(), parts[1].parse::<u32>())
                {
                    current_lines.push(LineCoverage {
                        line: line_num,
                        hits,
                        branch_coverage: None,
                    });
                }
            }
        } else if line.starts_with("BRDA:") {
            // Branch data: BRDA:<line>,<block>,<branch>,<taken>
            let parts: Vec<&str> = line[5..].split(',').collect();
            if parts.len() >= 4 {
                if let Ok(line_num) = parts[0].parse::<u32>() {
                    let taken = if parts[3] == "-" {
                        0
                    } else {
                        parts[3].parse::<u32>().unwrap_or(0)
                    };
                    let entry = current_branches.entry(line_num).or_insert(BranchCoverage {
                        covered: 0,
                        total: 0,
                    });
                    entry.total += 1;
                    if taken > 0 {
                        entry.covered += 1;
                    }
                }
            }
        } else if line.starts_with("FNF:") {
            // Functions found
            if let Ok(count) = line[4..].parse::<u32>() {
                current_functions_total = count;
            }
        } else if line.starts_with("FNH:") {
            // Functions hit
            if let Ok(count) = line[4..].parse::<u32>() {
                current_functions_hit = count;
            }
        } else if line == "end_of_record" {
            // End of file record
            if let Some(file_path) = current_file.take() {
                // Apply branch coverage to lines
                for line_cov in &mut current_lines {
                    if let Some(branch) = current_branches.get(&line_cov.line) {
                        line_cov.branch_coverage = Some(branch.clone());
                    }
                }

                // Sort lines
                current_lines.sort_by_key(|l| l.line);

                // Calculate file statistics
                let file_lines_total = current_lines.len() as u32;
                let file_lines_covered = current_lines.iter().filter(|l| l.hits > 0).count() as u32;
                let file_branches_total: u32 = current_branches.values().map(|b| b.total).sum();
                let file_branches_covered: u32 = current_branches.values().map(|b| b.covered).sum();

                let line_rate = if file_lines_total > 0 {
                    file_lines_covered as f64 / file_lines_total as f64
                } else {
                    0.0
                };
                let branch_rate = if file_branches_total > 0 {
                    file_branches_covered as f64 / file_branches_total as f64
                } else {
                    0.0
                };

                files.push(FileCoverage {
                    path: file_path,
                    lines: std::mem::take(&mut current_lines),
                    line_rate,
                    branch_rate,
                    functions_hit: current_functions_hit,
                    functions_total: current_functions_total,
                });

                total_lines += file_lines_total;
                covered_lines += file_lines_covered;
                total_branches += file_branches_total;
                covered_branches += file_branches_covered;
                total_functions += current_functions_total;
                covered_functions += current_functions_hit;

                current_branches.clear();
            }
        }
    }

    // Calculate summary percentages
    let lines_percentage = if total_lines > 0 {
        (covered_lines as f64 / total_lines as f64) * 100.0
    } else {
        0.0
    };
    let branches_percentage = if total_branches > 0 {
        (covered_branches as f64 / total_branches as f64) * 100.0
    } else {
        0.0
    };
    let functions_percentage = if total_functions > 0 {
        (covered_functions as f64 / total_functions as f64) * 100.0
    } else {
        0.0
    };

    Ok(CoverageReport {
        files,
        summary: CoverageSummary {
            lines_total: total_lines,
            lines_covered: covered_lines,
            lines_percentage,
            branches_total: total_branches,
            branches_covered: covered_branches,
            branches_percentage,
            functions_total: total_functions,
            functions_covered: covered_functions,
            functions_percentage,
        },
    })
}

/// Get coverage data for a specific file (from cached/loaded coverage)
#[tauri::command]
pub async fn testing_get_file_coverage(
    coverage_path: String,
    file_path: String,
) -> Result<Option<FileCoverage>, String> {
    let path = PathBuf::from(&coverage_path);

    if !path.exists() {
        return Ok(None);
    }

    let content = fs::read_to_string(&path)
        .await
        .map_err(|e| format!("Failed to read coverage file: {}", e))?;

    // Determine format and parse
    let report = if coverage_path.ends_with(".json") {
        parse_coverage_json(&content, "unknown")?
    } else {
        parse_lcov_coverage(&content)?
    };

    // Find the file
    let normalized_path = file_path.replace("\\", "/");
    Ok(report.files.into_iter().find(|f| {
        let f_normalized = f.path.replace("\\", "/");
        f_normalized == normalized_path
            || f_normalized.ends_with(&normalized_path)
            || normalized_path.ends_with(&f_normalized)
    }))
}

/// Result from running a single test
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestResult {
    pub test_name: String,
    pub file_path: String,
    pub status: TestStatus,
    pub duration_ms: Option<u64>,
    pub output: String,
    pub error_message: Option<String>,
    pub stack_trace: Option<String>,
}

/// Detect framework from file path extension and patterns
fn detect_framework_from_path(file_path: &str) -> TestFramework {
    let path_lower = file_path.to_lowercase();

    // Rust tests
    if path_lower.ends_with(".rs") {
        return TestFramework::Cargo;
    }

    // Python tests
    if path_lower.ends_with(".py") {
        return TestFramework::Pytest;
    }

    // Go tests
    if path_lower.ends_with("_test.go") {
        return TestFramework::Unknown; // Go framework - handle specially
    }

    // JavaScript/TypeScript tests - check for vitest/jest indicators
    if path_lower.ends_with(".test.ts")
        || path_lower.ends_with(".test.tsx")
        || path_lower.ends_with(".test.js")
        || path_lower.ends_with(".test.jsx")
        || path_lower.ends_with(".spec.ts")
        || path_lower.ends_with(".spec.tsx")
        || path_lower.ends_with(".spec.js")
        || path_lower.ends_with(".spec.jsx")
    {
        // Default to Vitest, but could be Jest - caller should specify if needed
        return TestFramework::Vitest;
    }

    TestFramework::Unknown
}

/// Run a single test by name
#[tauri::command]
pub async fn testing_run_single_test(
    file_path: String,
    test_name: String,
    line_number: u32,
    debug: bool,
) -> Result<TestResult, String> {
    let path = PathBuf::from(&file_path);

    // Get the project directory (parent of the test file, or search for project root)
    let project_dir =
        find_project_root(&path).unwrap_or_else(|| path.parent().unwrap_or(&path).to_path_buf());

    // Detect framework from file path
    let framework = detect_framework_from_path(&file_path);

    // Build command based on framework
    let (program, args) = match framework {
        TestFramework::Jest => build_jest_command(&file_path, &test_name, debug),
        TestFramework::Vitest => build_vitest_command(&file_path, &test_name, debug),
        TestFramework::Pytest => build_pytest_command(&file_path, &test_name, line_number, debug),
        TestFramework::Cargo => build_cargo_command(&test_name, debug),
        TestFramework::Mocha => build_mocha_command(&file_path, &test_name, debug),
        TestFramework::Unknown => {
            // Try to detect Go tests
            if file_path.ends_with("_test.go") {
                build_go_command(&file_path, &test_name, debug)
            } else {
                return Err(format!(
                    "Could not detect test framework for file: {}",
                    file_path
                ));
            }
        }
    };

    let start_time = std::time::Instant::now();

    // Execute the command
    let output = crate::process_utils::async_command(&program)
        .args(&args)
        .current_dir(&project_dir)
        .output()
        .await
        .map_err(|e| format!("Failed to run test command '{}': {}", program, e))?;

    let duration_ms = start_time.elapsed().as_millis() as u64;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();

    // Combine output
    let combined_output = if stderr.is_empty() {
        stdout.clone()
    } else if stdout.is_empty() {
        stderr.clone()
    } else {
        format!("{}\n{}", stdout, stderr)
    };

    // Parse the result
    let (status, error_message, stack_trace) =
        parse_test_output(&framework, output.status.success(), &stdout, &stderr);

    Ok(TestResult {
        test_name,
        file_path,
        status,
        duration_ms: Some(duration_ms),
        output: combined_output,
        error_message,
        stack_trace,
    })
}

/// Find the project root by looking for common project files
fn find_project_root(start_path: &PathBuf) -> Option<PathBuf> {
    let mut current = if start_path.is_file() {
        start_path.parent()?.to_path_buf()
    } else {
        start_path.clone()
    };

    let project_markers = [
        "package.json",
        "Cargo.toml",
        "pyproject.toml",
        "setup.py",
        "go.mod",
        ".git",
    ];

    loop {
        for marker in &project_markers {
            if current.join(marker).exists() {
                return Some(current);
            }
        }

        if !current.pop() {
            break;
        }
    }

    None
}

/// Build Jest command for running a single test
fn build_jest_command(file_path: &str, test_name: &str, debug: bool) -> (String, Vec<String>) {
    let mut args = vec![
        "jest".to_string(),
        file_path.to_string(),
        "--testNamePattern".to_string(),
        format!("^{}$", regex::escape(test_name)),
        "--no-coverage".to_string(),
    ];

    if debug {
        args.insert(0, "--inspect-brk".to_string());
    }

    ("npx".to_string(), args)
}

/// Build Vitest command for running a single test
fn build_vitest_command(file_path: &str, test_name: &str, debug: bool) -> (String, Vec<String>) {
    let mut args = vec![
        "vitest".to_string(),
        "run".to_string(),
        file_path.to_string(),
        "--testNamePattern".to_string(),
        format!("^{}$", regex::escape(test_name)),
    ];

    if debug {
        args.insert(0, "--inspect-brk".to_string());
    }

    ("npx".to_string(), args)
}

/// Build Pytest command for running a single test
fn build_pytest_command(
    file_path: &str,
    test_name: &str,
    _line_number: u32,
    debug: bool,
) -> (String, Vec<String>) {
    // Pytest can run specific tests with file::test_name or -k pattern
    let mut args = vec![
        format!("{}::{}", file_path, test_name),
        "-v".to_string(),
        "--tb=short".to_string(),
    ];

    if debug {
        // Use pytest with debugger
        args.insert(0, "--pdb".to_string());
    }

    ("pytest".to_string(), args)
}

/// Build Cargo test command for running a single test
fn build_cargo_command(test_name: &str, debug: bool) -> (String, Vec<String>) {
    let mut args = vec![
        "test".to_string(),
        test_name.to_string(),
        "--".to_string(),
        "--exact".to_string(),
        "--nocapture".to_string(),
    ];

    if debug {
        // For Rust debugging, we'd typically need to compile with debug symbols
        // and attach a debugger separately. Add test-threads=1 for easier debugging.
        args.push("--test-threads=1".to_string());
    }

    ("cargo".to_string(), args)
}

/// Build Mocha command for running a single test
fn build_mocha_command(file_path: &str, test_name: &str, debug: bool) -> (String, Vec<String>) {
    let mut args = vec![
        "mocha".to_string(),
        file_path.to_string(),
        "--grep".to_string(),
        format!("^{}$", regex::escape(test_name)),
    ];

    if debug {
        args.insert(0, "--inspect-brk".to_string());
    }

    ("npx".to_string(), args)
}

/// Build Go test command for running a single test
fn build_go_command(file_path: &str, test_name: &str, debug: bool) -> (String, Vec<String>) {
    let path = PathBuf::from(file_path);
    let package_dir = path
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| ".".to_string());

    let mut args = vec![
        "test".to_string(),
        "-v".to_string(),
        "-run".to_string(),
        format!("^{}$", test_name),
        format!("./{}", package_dir),
    ];

    if debug {
        // Use delve for Go debugging
        return (
            "dlv".to_string(),
            vec![
                "test".to_string(),
                format!("./{}", package_dir),
                "--".to_string(),
                "-test.run".to_string(),
                format!("^{}$", test_name),
            ],
        );
    }

    ("go".to_string(), args)
}

/// Parse test output to determine status and extract error information
fn parse_test_output(
    framework: &TestFramework,
    success: bool,
    stdout: &str,
    stderr: &str,
) -> (TestStatus, Option<String>, Option<String>) {
    if success {
        return (TestStatus::Passed, None, None);
    }

    let combined = format!("{}\n{}", stdout, stderr);

    // Try to extract error message and stack trace based on framework
    let (error_message, stack_trace) = match framework {
        TestFramework::Jest | TestFramework::Vitest | TestFramework::Mocha => {
            parse_js_test_error(&combined)
        }
        TestFramework::Pytest => parse_pytest_error(&combined),
        TestFramework::Cargo => parse_cargo_test_error(&combined),
        TestFramework::Unknown => {
            // Generic parsing - look for common patterns
            parse_generic_error(&combined)
        }
    };

    // Check if test was skipped
    let status = if combined.contains("skipped")
        || combined.contains("pending")
        || combined.contains("todo")
    {
        TestStatus::Skipped
    } else {
        TestStatus::Failed
    };

    (status, error_message, stack_trace)
}

/// Parse JavaScript test framework error output
fn parse_js_test_error(output: &str) -> (Option<String>, Option<String>) {
    let mut error_message = None;
    let mut stack_trace = None;

    // Look for assertion error patterns
    for line in output.lines() {
        let trimmed = line.trim();

        // Jest/Vitest error patterns
        if trimmed.starts_with("Expected:")
            || trimmed.starts_with("Received:")
            || trimmed.starts_with("expect(")
            || trimmed.contains("AssertionError")
            || trimmed.contains("Error:")
        {
            if error_message.is_none() {
                error_message = Some(trimmed.to_string());
            }
        }

        // Stack trace starts with "at "
        if trimmed.starts_with("at ") {
            if stack_trace.is_none() {
                stack_trace = Some(String::new());
            }
            if let Some(ref mut trace) = stack_trace {
                trace.push_str(trimmed);
                trace.push('\n');
            }
        }
    }

    (error_message, stack_trace)
}

/// Parse Pytest error output
fn parse_pytest_error(output: &str) -> (Option<String>, Option<String>) {
    let mut error_message = None;
    let mut stack_trace = None;
    let mut in_traceback = false;

    for line in output.lines() {
        let trimmed = line.trim();

        // Pytest assertion patterns
        if trimmed.starts_with("AssertionError")
            || trimmed.starts_with("E       ")
            || trimmed.contains("assert ")
        {
            if error_message.is_none() {
                error_message = Some(trimmed.trim_start_matches("E       ").to_string());
            }
        }

        // Traceback
        if trimmed.starts_with("Traceback") || trimmed.starts_with(">") || in_traceback {
            in_traceback = true;
            if stack_trace.is_none() {
                stack_trace = Some(String::new());
            }
            if let Some(ref mut trace) = stack_trace {
                trace.push_str(line);
                trace.push('\n');
            }
        }
    }

    (error_message, stack_trace)
}

/// Parse Cargo test error output
fn parse_cargo_test_error(output: &str) -> (Option<String>, Option<String>) {
    let mut error_message = None;
    let mut stack_trace = None;
    let mut in_panic = false;

    for line in output.lines() {
        let trimmed = line.trim();

        // Rust panic/assertion patterns
        if trimmed.starts_with("thread '") && trimmed.contains("panicked at") {
            error_message = Some(trimmed.to_string());
            in_panic = true;
        } else if trimmed.starts_with("assertion")
            || trimmed.contains("left:")
            || trimmed.contains("right:")
        {
            if error_message.is_none() {
                error_message = Some(trimmed.to_string());
            }
        }

        // Stack backtrace
        if in_panic
            && (trimmed.contains("stack backtrace:")
                || trimmed.starts_with("   ") && trimmed.contains("at "))
        {
            if stack_trace.is_none() {
                stack_trace = Some(String::new());
            }
            if let Some(ref mut trace) = stack_trace {
                trace.push_str(line);
                trace.push('\n');
            }
        }
    }

    (error_message, stack_trace)
}

/// Generic error parsing for unknown frameworks
fn parse_generic_error(output: &str) -> (Option<String>, Option<String>) {
    let mut error_message = None;

    for line in output.lines() {
        let trimmed = line.trim();

        // Common error patterns
        if trimmed.contains("FAIL")
            || trimmed.contains("Error")
            || trimmed.contains("error")
            || trimmed.contains("failed")
        {
            if error_message.is_none() {
                error_message = Some(trimmed.to_string());
            }
            break;
        }
    }

    (error_message, None)
}

/// Run a single test with streaming output
#[tauri::command]
pub async fn testing_run_streaming(
    project_path: String,
    framework: String,
    test_ids: Vec<String>,
    coverage: bool,
    app: AppHandle,
) -> Result<String, String> {
    let run_id = Uuid::new_v4().to_string();
    let path = PathBuf::from(&project_path);

    // Build command based on framework
    let (program, mut args) = match framework.to_lowercase().as_str() {
        "jest" => {
            let mut args = vec!["jest".to_string()];
            if coverage {
                args.push("--coverage".to_string());
            }
            args.push("--json".to_string());
            args.push("--outputFile=.test-results.json".to_string());
            ("npx", args)
        }
        "vitest" => {
            let mut args = vec!["vitest".to_string(), "run".to_string()];
            if coverage {
                args.push("--coverage".to_string());
            }
            args.push("--reporter=json".to_string());
            ("npx", args)
        }
        "mocha" => {
            let args = vec![
                "mocha".to_string(),
                "--reporter".to_string(),
                "json".to_string(),
            ];
            ("npx", args)
        }
        "pytest" => {
            let mut args = vec!["--tb=short".to_string(), "-v".to_string()];
            if coverage {
                args.push("--cov".to_string());
            }
            ("pytest", args)
        }
        "cargo" => {
            let mut args = vec!["test".to_string()];
            args.push("--".to_string());
            args.push("--nocapture".to_string());
            ("cargo", args)
        }
        _ => return Err("Unknown framework".to_string()),
    };

    // Add test IDs/patterns
    if !test_ids.is_empty() {
        match framework.to_lowercase().as_str() {
            "jest" | "vitest" => {
                args.push("--testPathPattern".to_string());
                args.push(test_ids.join("|"));
            }
            "pytest" => {
                args.push("-k".to_string());
                args.push(test_ids.join(" or "));
            }
            "cargo" => {
                for id in test_ids {
                    args.push(id);
                }
            }
            _ => {}
        }
    }

    let run_id_clone = run_id.clone();
    let app_clone = app.clone();

    // Spawn test process with streaming output
    tokio::spawn(async move {
        let mut child = match crate::process_utils::async_command(program)
            .args(&args)
            .current_dir(&path)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(c) => c,
            Err(e) => {
                let _ = app_clone.emit(
                    "testing:run-error",
                    serde_json::json!({
                        "run_id": run_id_clone,
                        "error": format!("Failed to spawn test process: {}", e),
                    }),
                );
                return;
            }
        };

        // Emit started event
        let _ = app_clone.emit(
            "testing:run-started",
            serde_json::json!({
                "run_id": run_id_clone,
                "framework": framework,
            }),
        );

        // Stream stdout
        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            let mut lines = reader.lines();
            let app_for_stdout = app_clone.clone();
            let run_id_for_stdout = run_id_clone.clone();

            tokio::spawn(async move {
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = app_for_stdout.emit(
                        "testing:output",
                        serde_json::json!({
                            "run_id": run_id_for_stdout,
                            "output": line,
                            "stream": "stdout",
                        }),
                    );
                }
            });
        }

        // Stream stderr
        if let Some(stderr) = child.stderr.take() {
            let reader = BufReader::new(stderr);
            let mut lines = reader.lines();
            let app_for_stderr = app_clone.clone();
            let run_id_for_stderr = run_id_clone.clone();

            tokio::spawn(async move {
                while let Ok(Some(line)) = lines.next_line().await {
                    let _ = app_for_stderr.emit(
                        "testing:output",
                        serde_json::json!({
                            "run_id": run_id_for_stderr,
                            "output": line,
                            "stream": "stderr",
                        }),
                    );
                }
            });
        }

        // Wait for process to complete
        let status = child.wait().await;
        let exit_code = status.map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);

        let _ = app_clone.emit(
            "testing:run-complete",
            serde_json::json!({
                "run_id": run_id_clone,
                "exit_code": exit_code,
                "success": exit_code == 0,
            }),
        );
    });

    Ok(run_id)
}
