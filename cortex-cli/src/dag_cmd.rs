//! Task DAG CLI command for dependency-aware task execution.
//!
//! This module provides a comprehensive CLI interface for managing and executing
//! task DAGs (Directed Acyclic Graphs) with proper dependency resolution,
//! parallel execution, and failure propagation.
//!
//! # Features
//!
//! - **DAG Creation**: Create task graphs from YAML/JSON specs
//! - **Dependency Resolution**: Automatic topological sorting
//! - **Parallel Execution**: Run independent tasks concurrently
//! - **Failure Propagation**: Skip dependent tasks on failure
//! - **Progress Tracking**: Real-time status updates
//! - **Persistence**: Save and resume DAG execution
//!
//! # Usage
//!
//! ```bash
//! # Create a DAG from a spec file
//! cortex dag create --file tasks.yaml
//!
//! # Execute a DAG
//! cortex dag run --file tasks.yaml
//!
//! # Show DAG status
//! cortex dag status --id <dag-id>
//!
//! # List all DAGs
//! cortex dag list
//! ```

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand, ValueEnum};
use cortex_agents::task::{
    DagHydrator, DagStore, Task, TaskDag, TaskId, TaskSpec, TaskStatus,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock, Semaphore};

use crate::styled_output::{print_error, print_info, print_success};

/// Maximum concurrent task execution limit.
const DEFAULT_MAX_CONCURRENT: usize = 4;

/// Default task timeout in seconds.
const DEFAULT_TASK_TIMEOUT_SECS: u64 = 300;

/// Output format for DAG commands.
#[derive(Debug, Clone, Copy, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DagOutputFormat {
    /// Human-readable formatted output with colors.
    #[default]
    Text,
    /// JSON output for machine processing.
    Json,
    /// Compact single-line format for scripting.
    Compact,
}

/// Execution strategy for DAG tasks.
#[derive(Debug, Clone, Copy, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionStrategy {
    /// Execute tasks in parallel where possible.
    #[default]
    Parallel,
    /// Execute tasks sequentially in topological order.
    Sequential,
    /// Dry run - validate DAG without executing.
    DryRun,
}

/// Failure handling mode for task execution.
#[derive(Debug, Clone, Copy, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FailureMode {
    /// Stop execution on first failure (default).
    #[default]
    FailFast,
    /// Skip failed task's dependents but continue others.
    SkipDependents,
    /// Ignore failures and continue all tasks.
    Continue,
}

/// DAG CLI command group.
#[derive(Debug, Parser)]
#[command(
    name = "dag",
    about = "Task DAG execution and management",
    long_about = "Manage and execute task DAGs (Directed Acyclic Graphs) with dependency resolution."
)]
pub struct DagCli {
    #[command(subcommand)]
    pub command: DagCommands,
}

/// DAG subcommands.
#[derive(Debug, Subcommand)]
pub enum DagCommands {
    /// Create a new task DAG from a specification file.
    #[command(visible_alias = "new")]
    Create(DagCreateArgs),

    /// Execute a task DAG.
    #[command(visible_alias = "exec")]
    Run(DagRunArgs),

    /// Show the status of a DAG.
    #[command(visible_alias = "info")]
    Status(DagStatusArgs),

    /// List all DAGs.
    #[command(visible_alias = "ls")]
    List(DagListArgs),

    /// Validate a DAG specification.
    #[command(visible_alias = "check")]
    Validate(DagValidateArgs),

    /// Visualize a DAG structure.
    #[command(visible_alias = "viz")]
    Graph(DagGraphArgs),

    /// Delete a DAG.
    #[command(visible_alias = "rm")]
    Delete(DagDeleteArgs),

    /// Resume a partially executed DAG.
    Resume(DagResumeArgs),
}

/// Arguments for DAG creation.
#[derive(Debug, Parser)]
pub struct DagCreateArgs {
    /// Path to task specification file (YAML or JSON).
    #[arg(short = 'f', long = "file", required = true)]
    pub file: PathBuf,

    /// Custom DAG ID (generated if not provided).
    #[arg(short = 'i', long = "id")]
    pub id: Option<String>,

    /// Validate only, don't save.
    #[arg(long = "dry-run")]
    pub dry_run: bool,

    /// Output format.
    #[arg(long = "format", value_enum, default_value_t = DagOutputFormat::Text)]
    pub format: DagOutputFormat,
}

/// Arguments for DAG execution.
#[derive(Debug, Parser)]
pub struct DagRunArgs {
    /// Path to task specification file (YAML or JSON).
    #[arg(short = 'f', long = "file", required = true)]
    pub file: PathBuf,

    /// Maximum concurrent tasks.
    #[arg(short = 'j', long = "jobs", default_value_t = DEFAULT_MAX_CONCURRENT)]
    pub max_concurrent: usize,

    /// Task timeout in seconds.
    #[arg(short = 't', long = "timeout", default_value_t = DEFAULT_TASK_TIMEOUT_SECS)]
    pub timeout: u64,

    /// Execution strategy.
    #[arg(short = 's', long = "strategy", value_enum, default_value_t = ExecutionStrategy::Parallel)]
    pub strategy: ExecutionStrategy,

    /// Failure handling mode.
    #[arg(long = "on-failure", value_enum, default_value_t = FailureMode::FailFast)]
    pub failure_mode: FailureMode,

    /// Output format.
    #[arg(long = "format", value_enum, default_value_t = DagOutputFormat::Text)]
    pub format: DagOutputFormat,

    /// Quiet mode - minimal output.
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,

    /// Verbose mode - show task details.
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,

    /// Save DAG state for later resume.
    #[arg(long = "save")]
    pub save: bool,

    /// Custom DAG ID for saving.
    #[arg(long = "id")]
    pub id: Option<String>,

    /// Infer task dependencies from affected files.
    #[arg(long = "infer-deps")]
    pub infer_deps: bool,
}

/// Arguments for DAG status.
#[derive(Debug, Parser)]
pub struct DagStatusArgs {
    /// DAG ID to check.
    #[arg(required = true)]
    pub id: String,

    /// Output format.
    #[arg(long = "format", value_enum, default_value_t = DagOutputFormat::Text)]
    pub format: DagOutputFormat,

    /// Show detailed task information.
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,
}

/// Arguments for DAG listing.
#[derive(Debug, Parser)]
pub struct DagListArgs {
    /// Filter by status (pending, running, completed, failed).
    #[arg(long = "status")]
    pub status: Option<String>,

    /// Output format.
    #[arg(long = "format", value_enum, default_value_t = DagOutputFormat::Text)]
    pub format: DagOutputFormat,

    /// Maximum number of DAGs to show.
    #[arg(short = 'n', long = "limit")]
    pub limit: Option<usize>,
}

/// Arguments for DAG validation.
#[derive(Debug, Parser)]
pub struct DagValidateArgs {
    /// Path to task specification file.
    #[arg(short = 'f', long = "file", required = true)]
    pub file: PathBuf,

    /// Show validation details.
    #[arg(short = 'v', long = "verbose")]
    pub verbose: bool,
}

/// Arguments for DAG visualization.
#[derive(Debug, Parser)]
pub struct DagGraphArgs {
    /// Path to task specification file.
    #[arg(short = 'f', long = "file", required = true)]
    pub file: PathBuf,

    /// Output format (ascii, dot, mermaid).
    #[arg(long = "output", default_value = "ascii")]
    pub output: String,
}

/// Arguments for DAG deletion.
#[derive(Debug, Parser)]
pub struct DagDeleteArgs {
    /// DAG ID to delete.
    #[arg(required = true)]
    pub id: String,

    /// Skip confirmation prompt.
    #[arg(short = 'y', long = "yes")]
    pub yes: bool,
}

/// Arguments for DAG resume.
#[derive(Debug, Parser)]
pub struct DagResumeArgs {
    /// DAG ID to resume.
    #[arg(required = true)]
    pub id: String,

    /// Maximum concurrent tasks.
    #[arg(short = 'j', long = "jobs", default_value_t = DEFAULT_MAX_CONCURRENT)]
    pub max_concurrent: usize,

    /// Task timeout in seconds.
    #[arg(short = 't', long = "timeout", default_value_t = DEFAULT_TASK_TIMEOUT_SECS)]
    pub timeout: u64,

    /// Failure handling mode.
    #[arg(long = "on-failure", value_enum, default_value_t = FailureMode::FailFast)]
    pub failure_mode: FailureMode,

    /// Output format.
    #[arg(long = "format", value_enum, default_value_t = DagOutputFormat::Text)]
    pub format: DagOutputFormat,
}

/// Task specification for YAML/JSON input.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSpecInput {
    /// Task name/identifier.
    pub name: String,
    /// Task description.
    #[serde(default)]
    pub description: String,
    /// Command to execute (optional).
    #[serde(default)]
    pub command: Option<String>,
    /// Task dependencies (names of tasks).
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// Files this task affects.
    #[serde(default)]
    pub affected_files: Vec<String>,
    /// Task priority (higher = runs first when parallel).
    #[serde(default)]
    pub priority: i32,
    /// Estimated duration in seconds.
    #[serde(default)]
    pub estimated_duration: Option<u64>,
    /// Custom metadata.
    #[serde(default)]
    pub metadata: HashMap<String, serde_json::Value>,
}

/// DAG specification from file.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DagSpecInput {
    /// DAG name.
    #[serde(default)]
    pub name: Option<String>,
    /// DAG description.
    #[serde(default)]
    pub description: Option<String>,
    /// List of tasks.
    pub tasks: Vec<TaskSpecInput>,
}

/// Result of a task execution.
#[derive(Debug, Clone)]
pub struct TaskExecutionResult {
    pub task_id: TaskId,
    pub task_name: String,
    pub status: TaskStatus,
    pub duration: Duration,
    pub output: Option<String>,
    pub error: Option<String>,
}

/// DAG execution statistics.
#[derive(Debug, Clone, Default)]
pub struct DagExecutionStats {
    pub total_tasks: usize,
    pub completed_tasks: usize,
    pub failed_tasks: usize,
    pub skipped_tasks: usize,
    pub total_duration: Duration,
    pub task_results: Vec<TaskExecutionResult>,
}

/// Task executor that runs the actual task commands.
pub struct TaskExecutor {
    timeout: Duration,
    verbose: bool,
}

impl TaskExecutor {
    pub fn new(timeout_secs: u64, verbose: bool) -> Self {
        Self {
            timeout: Duration::from_secs(timeout_secs),
            verbose,
        }
    }

    /// Execute a single task.
    pub async fn execute(&self, task: &Task) -> TaskExecutionResult {
        let start = Instant::now();
        let task_id = task.id.expect("Task must have an ID");

        // Get command from metadata if available
        let command = task
            .metadata
            .get("command")
            .and_then(|v| v.as_str())
            .map(String::from);

        if self.verbose {
            if let Some(ref cmd) = command {
                print_info(&format!("Executing task '{}': {}", task.name, cmd));
            } else {
                print_info(&format!(
                    "Executing task '{}': {}",
                    task.name, task.description
                ));
            }
        }

        // If there's a command, execute it
        let (status, output, error) = if let Some(cmd) = command {
            match self.run_command(&cmd).await {
                Ok(output) => (TaskStatus::Completed, Some(output), None),
                Err(e) => (TaskStatus::Failed, None, Some(e.to_string())),
            }
        } else {
            // Simulated task execution (no command)
            // In a real system, this would delegate to an agent or external executor
            (
                TaskStatus::Completed,
                Some(format!("Task '{}' completed (no command)", task.name)),
                None,
            )
        };

        TaskExecutionResult {
            task_id,
            task_name: task.name.clone(),
            status,
            duration: start.elapsed(),
            output,
            error,
        }
    }

    /// Run a shell command with timeout.
    async fn run_command(&self, cmd: &str) -> Result<String> {
        let timeout_duration = self.timeout;

        let result = tokio::time::timeout(timeout_duration, async {
            let output = tokio::process::Command::new("sh")
                .arg("-c")
                .arg(cmd)
                .output()
                .await
                .context("Failed to execute command")?;

            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                Ok(stdout)
            } else {
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                bail!("Command failed: {}", stderr);
            }
        })
        .await;

        match result {
            Ok(inner_result) => inner_result,
            Err(_) => bail!("Task timed out after {:?}", timeout_duration),
        }
    }
}

/// DAG scheduler that handles execution ordering and parallelism.
pub struct DagScheduler {
    dag: Arc<RwLock<TaskDag>>,
    executor: Arc<TaskExecutor>,
    max_concurrent: usize,
    failure_mode: FailureMode,
    stats: Arc<Mutex<DagExecutionStats>>,
    quiet: bool,
}

impl DagScheduler {
    pub fn new(
        dag: TaskDag,
        max_concurrent: usize,
        timeout_secs: u64,
        failure_mode: FailureMode,
        verbose: bool,
        quiet: bool,
    ) -> Self {
        let total_tasks = dag.len();
        Self {
            dag: Arc::new(RwLock::new(dag)),
            executor: Arc::new(TaskExecutor::new(timeout_secs, verbose)),
            max_concurrent,
            failure_mode,
            stats: Arc::new(Mutex::new(DagExecutionStats {
                total_tasks,
                ..Default::default()
            })),
            quiet,
        }
    }

    /// Execute the DAG with the configured strategy.
    pub async fn execute(&self) -> Result<DagExecutionStats> {
        let start = Instant::now();

        // Validate DAG has no cycles
        {
            let dag = self.dag.read().await;
            dag.topological_sort()
                .map_err(|e| anyhow::anyhow!("DAG validation failed: {}", e))?;
        }

        // Execute tasks
        self.run_parallel().await?;

        // Finalize stats
        let mut stats = self.stats.lock().await;
        stats.total_duration = start.elapsed();
        Ok(stats.clone())
    }

    /// Execute tasks in parallel with dependency awareness.
    async fn run_parallel(&self) -> Result<()> {
        let semaphore = Arc::new(Semaphore::new(self.max_concurrent));
        let mut handles: Vec<tokio::task::JoinHandle<Result<TaskExecutionResult>>> = Vec::new();
        let mut should_stop = false;

        loop {
            // Check if we should stop due to failure
            if should_stop {
                break;
            }

            // Get ready tasks
            let ready_tasks: Vec<Task> = {
                let dag = self.dag.read().await;
                dag.get_ready_tasks_by_priority()
                    .into_iter()
                    .cloned()
                    .collect()
            };

            if ready_tasks.is_empty() {
                // Wait for any running tasks to complete
                if handles.is_empty() {
                    break;
                }

                // Wait for at least one task to complete
                let (completed, _idx, remaining) = futures::future::select_all(handles).await;
                handles = remaining;

                match completed {
                    Ok(Ok(result)) => {
                        should_stop = self.handle_task_result(result).await?;
                    }
                    Ok(Err(e)) => {
                        print_error(&format!("Task execution error: {}", e));
                        if matches!(self.failure_mode, FailureMode::FailFast) {
                            should_stop = true;
                        }
                    }
                    Err(e) => {
                        print_error(&format!("Task panicked: {}", e));
                        if matches!(self.failure_mode, FailureMode::FailFast) {
                            should_stop = true;
                        }
                    }
                }
                continue;
            }

            // Start ready tasks up to concurrency limit
            for task in ready_tasks {
                let task_id = task.id.expect("Task must have ID");

                // Try to start the task
                {
                    let mut dag = self.dag.write().await;
                    if let Err(e) = dag.start_task(task_id, None) {
                        // Task may have been started by another iteration
                        if !self.quiet {
                            tracing::debug!("Could not start task {}: {}", task.name, e);
                        }
                        continue;
                    }
                }

                if !self.quiet {
                    print_info(&format!("⏳ Starting: {}", task.name));
                }

                let permit = semaphore.clone().acquire_owned().await.unwrap();
                let executor = self.executor.clone();
                let dag = self.dag.clone();
                let stats = self.stats.clone();
                let _failure_mode = self.failure_mode;
                let quiet = self.quiet;

                let handle = tokio::spawn(async move {
                    let result = executor.execute(&task).await;
                    drop(permit); // Release semaphore

                    // Update DAG state
                    let mut dag = dag.write().await;
                    match result.status {
                        TaskStatus::Completed => {
                            dag.complete_task(result.task_id, result.output.clone())
                                .ok();
                            if !quiet {
                                print_success(&format!(
                                    "✓ Completed: {} ({:.2}s)",
                                    result.task_name,
                                    result.duration.as_secs_f64()
                                ));
                            }
                        }
                        TaskStatus::Failed => {
                            dag.fail_task(result.task_id, result.error.clone().unwrap_or_default())
                                .ok();
                            print_error(&format!(
                                "✗ Failed: {} - {}",
                                result.task_name,
                                result.error.as_deref().unwrap_or("Unknown error")
                            ));
                        }
                        _ => {}
                    }

                    // Update stats
                    let mut stats = stats.lock().await;
                    match result.status {
                        TaskStatus::Completed => stats.completed_tasks += 1,
                        TaskStatus::Failed => stats.failed_tasks += 1,
                        TaskStatus::Skipped => stats.skipped_tasks += 1,
                        _ => {}
                    }
                    stats.task_results.push(result.clone());

                    Ok(result)
                });

                handles.push(handle);
            }

            // Small delay to prevent busy-waiting
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        // Wait for remaining tasks
        for handle in handles {
            match handle.await {
                Ok(Ok(result)) => {
                    self.handle_task_result(result).await.ok();
                }
                Ok(Err(e)) => {
                    print_error(&format!("Task error: {}", e));
                }
                Err(e) => {
                    print_error(&format!("Task panicked: {}", e));
                }
            }
        }

        Ok(())
    }

    /// Handle a task result and determine if execution should stop.
    async fn handle_task_result(&self, result: TaskExecutionResult) -> Result<bool> {
        match result.status {
            TaskStatus::Failed => match self.failure_mode {
                FailureMode::FailFast => Ok(true),
                FailureMode::SkipDependents => {
                    // Skip dependents is already handled by the DAG's fail_task method
                    Ok(false)
                }
                FailureMode::Continue => Ok(false),
            },
            _ => Ok(false),
        }
    }

    /// Execute tasks sequentially in topological order.
    pub async fn execute_sequential(&self) -> Result<DagExecutionStats> {
        let start = Instant::now();

        // Get topological order
        let order = {
            let dag = self.dag.read().await;
            dag.topological_sort()
                .map_err(|e| anyhow::anyhow!("DAG validation failed: {}", e))?
        };

        for task_id in order {
            let task = {
                let dag = self.dag.read().await;
                dag.get_task(task_id).cloned()
            };

            let Some(task) = task else {
                continue;
            };

            // Skip if not ready (dependencies failed)
            if task.status != TaskStatus::Ready && task.status != TaskStatus::Pending {
                continue;
            }

            // Check if dependencies are satisfied
            {
                let dag = self.dag.read().await;
                let deps = dag.get_dependencies(task_id);
                if let Some(deps) = deps {
                    let any_failed = deps.iter().any(|&dep_id| {
                        dag.get_task(dep_id)
                            .map(|t| matches!(t.status, TaskStatus::Failed | TaskStatus::Skipped))
                            .unwrap_or(false)
                    });

                    if any_failed {
                        let mut dag_mut = self.dag.write().await;
                        dag_mut.skip_task(task_id).ok();
                        continue;
                    }
                }
            }

            // Start task
            {
                let mut dag = self.dag.write().await;
                dag.start_task(task_id, None).ok();
            }

            if !self.quiet {
                print_info(&format!("⏳ Running: {}", task.name));
            }

            // Execute
            let result = self.executor.execute(&task).await;

            // Update DAG
            {
                let mut dag = self.dag.write().await;
                match result.status {
                    TaskStatus::Completed => {
                        dag.complete_task(result.task_id, result.output.clone())
                            .ok();
                        if !self.quiet {
                            print_success(&format!(
                                "✓ Completed: {} ({:.2}s)",
                                result.task_name,
                                result.duration.as_secs_f64()
                            ));
                        }
                    }
                    TaskStatus::Failed => {
                        dag.fail_task(result.task_id, result.error.clone().unwrap_or_default())
                            .ok();
                        print_error(&format!(
                            "✗ Failed: {} - {}",
                            result.task_name,
                            result.error.as_deref().unwrap_or("Unknown error")
                        ));

                        if matches!(self.failure_mode, FailureMode::FailFast) {
                            break;
                        }
                    }
                    _ => {}
                }
            }

            // Update stats
            {
                let mut stats = self.stats.lock().await;
                match result.status {
                    TaskStatus::Completed => stats.completed_tasks += 1,
                    TaskStatus::Failed => stats.failed_tasks += 1,
                    TaskStatus::Skipped => stats.skipped_tasks += 1,
                    _ => {}
                }
                stats.task_results.push(result);
            }
        }

        // Finalize stats
        let mut stats = self.stats.lock().await;
        stats.total_duration = start.elapsed();
        Ok(stats.clone())
    }
}

/// Run the DAG CLI command.
pub async fn run(cli: DagCli) -> Result<()> {
    match cli.command {
        DagCommands::Create(args) => run_create(args).await,
        DagCommands::Run(args) => run_execute(args).await,
        DagCommands::Status(args) => run_status(args).await,
        DagCommands::List(args) => run_list(args).await,
        DagCommands::Validate(args) => run_validate(args).await,
        DagCommands::Graph(args) => run_graph(args).await,
        DagCommands::Delete(args) => run_delete(args).await,
        DagCommands::Resume(args) => run_resume(args).await,
    }
}

/// Load DAG specification from file.
fn load_spec(path: &PathBuf) -> Result<DagSpecInput> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read file: {}", path.display()))?;

    // Detect format from extension
    let spec: DagSpecInput = if path.extension().map(|e| e == "json").unwrap_or(false) {
        serde_json::from_str(&content).context("Failed to parse JSON")?
    } else {
        // Default to YAML
        serde_yaml::from_str(&content).context("Failed to parse YAML")?
    };

    Ok(spec)
}

/// Convert input spec to internal TaskSpec format.
fn convert_specs(input: &DagSpecInput) -> Vec<TaskSpec> {
    input
        .tasks
        .iter()
        .map(|t| {
            let mut spec = TaskSpec::new(&t.name, &t.description)
                .with_priority(t.priority)
                .with_affected_files(t.affected_files.clone());

            if let Some(duration) = t.estimated_duration {
                spec = spec.with_estimated_duration(duration);
            }

            for dep in &t.depends_on {
                spec = spec.depends_on(dep);
            }

            // Store command in metadata
            if let Some(cmd) = &t.command {
                spec = spec.with_metadata("command", serde_json::json!(cmd));
            }

            for (key, value) in &t.metadata {
                spec = spec.with_metadata(key, value.clone());
            }

            spec
        })
        .collect()
}

/// Create a DAG from specification.
async fn run_create(args: DagCreateArgs) -> Result<()> {
    let spec = load_spec(&args.file)?;
    let specs = convert_specs(&spec);

    let dag = DagHydrator::new()
        .hydrate_from_specs(&specs)
        .map_err(|e| anyhow::anyhow!("Failed to create DAG: {}", e))?;

    if args.dry_run {
        print_success(&format!("✓ DAG is valid ({} tasks)", dag.len()));
        return Ok(());
    }

    // Generate ID if not provided
    let id = args.id.unwrap_or_else(|| {
        let now = chrono::Utc::now();
        format!(
            "dag-{}-{}",
            spec.name.as_deref().unwrap_or("unnamed"),
            now.format("%Y%m%d-%H%M%S")
        )
    });

    // Get storage path
    let store_path = get_dag_store_path()?;
    let store = DagStore::new(&store_path);
    store.save(&id, &dag).await?;

    match args.format {
        DagOutputFormat::Text => {
            print_success(&format!("✓ Created DAG '{}' with {} tasks", id, dag.len()));
            println!();
            print_dag_summary(&dag);
        }
        DagOutputFormat::Json => {
            let output = serde_json::json!({
                "id": id,
                "task_count": dag.len(),
                "status": "created"
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        DagOutputFormat::Compact => {
            println!("{} {} tasks", id, dag.len());
        }
    }

    Ok(())
}

/// Execute a DAG.
async fn run_execute(args: DagRunArgs) -> Result<()> {
    let spec = load_spec(&args.file)?;
    let specs = convert_specs(&spec);

    let hydrator = if args.infer_deps {
        DagHydrator::new().with_file_inference()
    } else {
        DagHydrator::new()
    };

    let dag = hydrator
        .hydrate_from_specs(&specs)
        .map_err(|e| anyhow::anyhow!("Failed to create DAG: {}", e))?;

    if matches!(args.strategy, ExecutionStrategy::DryRun) {
        // Dry run - just validate
        dag.topological_sort()
            .map_err(|e| anyhow::anyhow!("DAG validation failed: {}", e))?;
        print_success(&format!(
            "✓ DAG is valid ({} tasks in execution order)",
            dag.len()
        ));
        println!();
        print_execution_order(&dag)?;
        return Ok(());
    }

    if !args.quiet {
        println!();
        print_info(&format!(
            "Executing DAG with {} tasks (max {} concurrent)",
            dag.len(),
            args.max_concurrent
        ));
        println!();
    }

    let scheduler = DagScheduler::new(
        dag.clone(),
        args.max_concurrent,
        args.timeout,
        args.failure_mode,
        args.verbose,
        args.quiet,
    );

    let stats = match args.strategy {
        ExecutionStrategy::Parallel => scheduler.execute().await?,
        ExecutionStrategy::Sequential => scheduler.execute_sequential().await?,
        ExecutionStrategy::DryRun => unreachable!(),
    };

    // Save if requested
    if args.save {
        let id = args.id.unwrap_or_else(|| {
            let now = chrono::Utc::now();
            format!(
                "dag-{}-{}",
                spec.name.as_deref().unwrap_or("run"),
                now.format("%Y%m%d-%H%M%S")
            )
        });
        let store_path = get_dag_store_path()?;
        let store = DagStore::new(&store_path);
        let dag = scheduler.dag.read().await;
        store.save(&id, &*dag).await?;
        if !args.quiet {
            print_info(&format!("DAG saved with ID: {}", id));
        }
    }

    // Print summary
    if !args.quiet {
        println!();
        print_execution_summary(&stats, args.format);
    }

    // Exit with error if any tasks failed
    if stats.failed_tasks > 0 {
        bail!(
            "{} task(s) failed, {} skipped",
            stats.failed_tasks,
            stats.skipped_tasks
        );
    }

    Ok(())
}

/// Show DAG status.
async fn run_status(args: DagStatusArgs) -> Result<()> {
    let store_path = get_dag_store_path()?;
    let store = DagStore::new(&store_path);

    let dag = store.load(&args.id).await.map_err(|e| match e {
        cortex_agents::task::PersistenceError::NotFound(_) => {
            anyhow::anyhow!("DAG '{}' not found", args.id)
        }
        e => anyhow::anyhow!("Failed to load DAG: {}", e),
    })?;

    let counts = dag.status_counts();

    match args.format {
        DagOutputFormat::Text => {
            println!("DAG: {}", args.id);
            println!("Total tasks: {}", dag.len());
            println!();
            println!("Status:");
            for (status, count) in counts {
                let icon = match status {
                    TaskStatus::Pending => "⏳",
                    TaskStatus::Ready => "🔵",
                    TaskStatus::Running => "🔄",
                    TaskStatus::Completed => "✓",
                    TaskStatus::Failed => "✗",
                    TaskStatus::Skipped => "⏭",
                    TaskStatus::Cancelled => "⛔",
                };
                println!("  {} {:?}: {}", icon, status, count);
            }

            if args.verbose {
                println!();
                println!("Tasks:");
                for task in dag.all_tasks() {
                    let status_icon = match task.status {
                        TaskStatus::Pending => "⏳",
                        TaskStatus::Ready => "🔵",
                        TaskStatus::Running => "🔄",
                        TaskStatus::Completed => "✓",
                        TaskStatus::Failed => "✗",
                        TaskStatus::Skipped => "⏭",
                        TaskStatus::Cancelled => "⛔",
                    };
                    println!("  {} {} - {}", status_icon, task.name, task.description);
                    if let Some(error) = &task.error {
                        println!("      Error: {}", error);
                    }
                }
            }
        }
        DagOutputFormat::Json => {
            let status_counts: HashMap<String, usize> = counts
                .into_iter()
                .map(|(k, v)| (format!("{:?}", k).to_lowercase(), v))
                .collect();

            let output = serde_json::json!({
                "id": args.id,
                "total_tasks": dag.len(),
                "status_counts": status_counts,
                "is_complete": dag.is_complete(),
                "all_succeeded": dag.all_succeeded()
            });
            println!("{}", serde_json::to_string_pretty(&output)?);
        }
        DagOutputFormat::Compact => {
            let completed = counts.get(&TaskStatus::Completed).unwrap_or(&0);
            let failed = counts.get(&TaskStatus::Failed).unwrap_or(&0);
            println!(
                "{} {}/{} completed, {} failed",
                args.id,
                completed,
                dag.len(),
                failed
            );
        }
    }

    Ok(())
}

/// List all DAGs.
async fn run_list(args: DagListArgs) -> Result<()> {
    let store_path = get_dag_store_path()?;
    let store = DagStore::new(&store_path);

    let ids = store.list().await?;

    if ids.is_empty() {
        print_info("No DAGs found");
        return Ok(());
    }

    let limit = args.limit.unwrap_or(ids.len());
    let ids: Vec<_> = ids.into_iter().take(limit).collect();

    match args.format {
        DagOutputFormat::Text => {
            println!("DAGs:");
            for id in &ids {
                if let Ok(dag) = store.load(id).await {
                    let counts = dag.status_counts();
                    let completed = counts.get(&TaskStatus::Completed).unwrap_or(&0);
                    let failed = counts.get(&TaskStatus::Failed).unwrap_or(&0);
                    let status = if dag.all_succeeded() {
                        "✓"
                    } else if *failed > 0 {
                        "✗"
                    } else if dag.is_complete() {
                        "⏭"
                    } else {
                        "⏳"
                    };
                    println!(
                        "  {} {} ({}/{} tasks, {} failed)",
                        status,
                        id,
                        completed,
                        dag.len(),
                        failed
                    );
                } else {
                    println!("  ? {} (error loading)", id);
                }
            }
        }
        DagOutputFormat::Json => {
            let mut dags = Vec::new();
            for id in &ids {
                if let Ok(dag) = store.load(id).await {
                    let counts = dag.status_counts();
                    dags.push(serde_json::json!({
                        "id": id,
                        "task_count": dag.len(),
                        "is_complete": dag.is_complete(),
                        "all_succeeded": dag.all_succeeded(),
                        "completed": counts.get(&TaskStatus::Completed).unwrap_or(&0),
                        "failed": counts.get(&TaskStatus::Failed).unwrap_or(&0)
                    }));
                }
            }
            println!("{}", serde_json::to_string_pretty(&dags)?);
        }
        DagOutputFormat::Compact => {
            for id in &ids {
                if let Ok(dag) = store.load(id).await {
                    let counts = dag.status_counts();
                    let completed = counts.get(&TaskStatus::Completed).unwrap_or(&0);
                    println!("{} {}/{}", id, completed, dag.len());
                }
            }
        }
    }

    Ok(())
}

/// Validate a DAG specification.
async fn run_validate(args: DagValidateArgs) -> Result<()> {
    let spec = load_spec(&args.file)?;
    let specs = convert_specs(&spec);

    // Check for cycle detection and other issues
    match DagHydrator::new().hydrate_from_specs(&specs) {
        Ok(dag) => {
            // Verify topological sort works
            match dag.topological_sort() {
                Ok(order) => {
                    print_success(&format!(
                        "✓ DAG is valid ({} tasks, no cycles detected)",
                        dag.len()
                    ));

                    if args.verbose {
                        println!();
                        println!("Execution order:");
                        for (i, task_id) in order.iter().enumerate() {
                            if let Some(task) = dag.get_task(*task_id) {
                                println!("  {}. {}", i + 1, task.name);
                            }
                        }

                        // Check for independent tasks (parallel opportunities)
                        let ready = dag.get_ready_tasks();
                        if ready.len() > 1 {
                            println!();
                            println!("Parallelization: {} tasks can run immediately", ready.len());
                            for task in ready {
                                println!("  - {}", task.name);
                            }
                        }
                    }
                }
                Err(e) => {
                    print_error(&format!("✗ DAG validation failed: {}", e));
                    bail!("Validation failed");
                }
            }
        }
        Err(e) => {
            print_error(&format!("✗ DAG creation failed: {}", e));
            bail!("Validation failed");
        }
    }

    Ok(())
}

/// Visualize DAG structure.
async fn run_graph(args: DagGraphArgs) -> Result<()> {
    let spec = load_spec(&args.file)?;
    let specs = convert_specs(&spec);

    let dag = DagHydrator::new()
        .hydrate_from_specs(&specs)
        .map_err(|e| anyhow::anyhow!("Failed to create DAG: {}", e))?;

    match args.output.as_str() {
        "dot" => print_dot_graph(&dag, &spec),
        "mermaid" => print_mermaid_graph(&dag, &spec),
        _ => print_ascii_graph(&dag, &spec),
    }

    Ok(())
}

/// Delete a DAG.
async fn run_delete(args: DagDeleteArgs) -> Result<()> {
    let store_path = get_dag_store_path()?;
    let store = DagStore::new(&store_path);

    if !store.exists(&args.id) {
        bail!("DAG '{}' not found", args.id);
    }

    if !args.yes {
        print!("Delete DAG '{}'? [y/N] ", args.id);
        io::stdout().flush()?;
        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            print_info("Cancelled");
            return Ok(());
        }
    }

    store.delete(&args.id).await?;
    print_success(&format!("✓ Deleted DAG '{}'", args.id));

    Ok(())
}

/// Resume a partially executed DAG.
async fn run_resume(args: DagResumeArgs) -> Result<()> {
    let store_path = get_dag_store_path()?;
    let store = DagStore::new(&store_path);

    let dag = store.load(&args.id).await.map_err(|e| match e {
        cortex_agents::task::PersistenceError::NotFound(_) => {
            anyhow::anyhow!("DAG '{}' not found", args.id)
        }
        e => anyhow::anyhow!("Failed to load DAG: {}", e),
    })?;

    if dag.is_complete() {
        print_info("DAG has already completed");
        return Ok(());
    }

    let counts = dag.status_counts();
    let pending = counts.get(&TaskStatus::Pending).unwrap_or(&0)
        + counts.get(&TaskStatus::Ready).unwrap_or(&0);
    let completed = counts.get(&TaskStatus::Completed).unwrap_or(&0);

    print_info(&format!(
        "Resuming DAG '{}' ({} completed, {} remaining)",
        args.id, completed, pending
    ));
    println!();

    let scheduler = DagScheduler::new(
        dag,
        args.max_concurrent,
        args.timeout,
        args.failure_mode,
        true,
        false,
    );

    let stats = scheduler.execute().await?;

    // Save updated state
    let dag = scheduler.dag.read().await;
    store.save(&args.id, &*dag).await?;

    println!();
    print_execution_summary(&stats, args.format);

    if stats.failed_tasks > 0 {
        bail!(
            "{} task(s) failed, {} skipped",
            stats.failed_tasks,
            stats.skipped_tasks
        );
    }

    Ok(())
}

// ============================================================================
// Helper functions
// ============================================================================

/// Get the DAG store path.
fn get_dag_store_path() -> Result<PathBuf> {
    let data_dir = dirs::data_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/share")))
        .context("Could not determine data directory")?;
    Ok(data_dir.join("cortex").join("dags"))
}

/// Print a summary of the DAG.
fn print_dag_summary(dag: &TaskDag) {
    println!("Tasks:");
    for task in dag.all_tasks() {
        let deps = dag
            .get_dependencies(task.id.unwrap())
            .map(|d| d.len())
            .unwrap_or(0);
        let dep_str = if deps > 0 {
            format!(" (depends on {} tasks)", deps)
        } else {
            String::new()
        };
        println!("  - {}{}", task.name, dep_str);
    }
}

/// Print execution order.
fn print_execution_order(dag: &TaskDag) -> Result<()> {
    let order = dag
        .topological_sort()
        .map_err(|e| anyhow::anyhow!("Failed to sort: {}", e))?;

    println!("Execution order:");
    for (i, task_id) in order.iter().enumerate() {
        if let Some(task) = dag.get_task(*task_id) {
            println!("  {}. {}", i + 1, task.name);
        }
    }

    Ok(())
}

/// Print execution summary.
fn print_execution_summary(stats: &DagExecutionStats, format: DagOutputFormat) {
    match format {
        DagOutputFormat::Text => {
            println!("═══════════════════════════════════════");
            println!("Execution Summary");
            println!("═══════════════════════════════════════");
            println!(
                "Total:     {} tasks",
                stats.completed_tasks + stats.failed_tasks + stats.skipped_tasks
            );
            println!("Completed: {} tasks", stats.completed_tasks);
            println!("Failed:    {} tasks", stats.failed_tasks);
            println!("Skipped:   {} tasks", stats.skipped_tasks);
            println!("Duration:  {:.2}s", stats.total_duration.as_secs_f64());
        }
        DagOutputFormat::Json => {
            let output = serde_json::json!({
                "completed": stats.completed_tasks,
                "failed": stats.failed_tasks,
                "skipped": stats.skipped_tasks,
                "duration_secs": stats.total_duration.as_secs_f64()
            });
            println!("{}", serde_json::to_string_pretty(&output).unwrap());
        }
        DagOutputFormat::Compact => {
            println!(
                "{}/{} completed, {} failed, {:.2}s",
                stats.completed_tasks,
                stats.completed_tasks + stats.failed_tasks + stats.skipped_tasks,
                stats.failed_tasks,
                stats.total_duration.as_secs_f64()
            );
        }
    }
}

/// Print ASCII graph representation.
fn print_ascii_graph(dag: &TaskDag, spec: &DagSpecInput) {
    println!("DAG: {}", spec.name.as_deref().unwrap_or("unnamed"));
    println!();

    // Group tasks by depth
    let order = dag.topological_sort().unwrap_or_default();
    let mut depth_map: HashMap<TaskId, usize> = HashMap::new();

    for task_id in &order {
        let deps = dag.get_dependencies(*task_id).cloned().unwrap_or_default();
        let max_dep_depth = deps
            .iter()
            .filter_map(|d| depth_map.get(d))
            .max()
            .copied()
            .unwrap_or(0);
        let depth = if deps.is_empty() {
            0
        } else {
            max_dep_depth + 1
        };
        depth_map.insert(*task_id, depth);
    }

    // Group by depth
    let max_depth = depth_map.values().max().copied().unwrap_or(0);
    for depth in 0..=max_depth {
        let tasks_at_depth: Vec<_> = order
            .iter()
            .filter(|id| depth_map.get(id) == Some(&depth))
            .collect();

        let indent = "  ".repeat(depth);
        for task_id in tasks_at_depth {
            if let Some(task) = dag.get_task(*task_id) {
                let deps = dag.get_dependencies(*task_id);
                let arrow = if deps.map(|d| !d.is_empty()).unwrap_or(false) {
                    "└─► "
                } else {
                    "● "
                };
                println!("{}{}{}", indent, arrow, task.name);
            }
        }
    }
}

/// Print Graphviz DOT format.
fn print_dot_graph(dag: &TaskDag, spec: &DagSpecInput) {
    println!("digraph DAG {{");
    println!("  rankdir=TB;");
    println!(
        "  label=\"{}\";",
        spec.name.as_deref().unwrap_or("Task DAG")
    );
    println!("  node [shape=box];");
    println!();

    for task in dag.all_tasks() {
        let task_id = task.id.unwrap();
        let color = match task.status {
            TaskStatus::Completed => "green",
            TaskStatus::Failed => "red",
            TaskStatus::Skipped => "gray",
            TaskStatus::Running => "yellow",
            _ => "white",
        };
        println!(
            "  \"{}\" [label=\"{}\", style=filled, fillcolor={}];",
            task_id.inner(),
            task.name,
            color
        );
    }

    println!();

    for task in dag.all_tasks() {
        let task_id = task.id.unwrap();
        if let Some(deps) = dag.get_dependencies(task_id) {
            for dep_id in deps {
                println!("  \"{}\" -> \"{}\";", dep_id.inner(), task_id.inner());
            }
        }
    }

    println!("}}");
}

/// Print Mermaid diagram format.
fn print_mermaid_graph(dag: &TaskDag, spec: &DagSpecInput) {
    println!("```mermaid");
    println!("graph TD");
    println!("  subgraph {}", spec.name.as_deref().unwrap_or("Task DAG"));

    // Create task ID to safe name mapping
    let mut id_to_name: HashMap<TaskId, String> = HashMap::new();
    for task in dag.all_tasks() {
        let task_id = task.id.unwrap();
        let safe_name = task.name.replace([' ', '-'], "_");
        id_to_name.insert(task_id, safe_name.clone());
        println!("    {}[{}]", safe_name, task.name);
    }

    for task in dag.all_tasks() {
        let task_id = task.id.unwrap();
        if let Some(deps) = dag.get_dependencies(task_id) {
            for dep_id in deps {
                if let (Some(from), Some(to)) = (id_to_name.get(dep_id), id_to_name.get(&task_id)) {
                    println!("    {} --> {}", from, to);
                }
            }
        }
    }

    println!("  end");
    println!("```");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_load_yaml_spec() {
        let yaml = r#"
name: test-dag
description: Test DAG
tasks:
  - name: setup
    description: Setup environment
  - name: build
    description: Build project
    depends_on:
      - setup
  - name: test
    description: Run tests
    depends_on:
      - build
"#;

        let spec: DagSpecInput = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(spec.name, Some("test-dag".to_string()));
        assert_eq!(spec.tasks.len(), 3);
        assert_eq!(spec.tasks[1].depends_on, vec!["setup"]);
    }

    #[test]
    fn test_convert_specs() {
        let input = DagSpecInput {
            name: Some("test".to_string()),
            description: None,
            tasks: vec![
                TaskSpecInput {
                    name: "a".to_string(),
                    description: "Task A".to_string(),
                    command: Some("echo A".to_string()),
                    depends_on: vec![],
                    affected_files: vec![],
                    priority: 10,
                    estimated_duration: None,
                    metadata: HashMap::new(),
                },
                TaskSpecInput {
                    name: "b".to_string(),
                    description: "Task B".to_string(),
                    command: None,
                    depends_on: vec!["a".to_string()],
                    affected_files: vec!["file.txt".to_string()],
                    priority: 5,
                    estimated_duration: Some(60),
                    metadata: HashMap::new(),
                },
            ],
        };

        let specs = convert_specs(&input);
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].priority, 10);
        assert_eq!(specs[1].depends_on, vec!["a"]);
    }

    #[test]
    fn test_dag_creation_with_cycle_detection() {
        let specs = vec![
            TaskSpec::new("a", "A").depends_on("c"),
            TaskSpec::new("b", "B").depends_on("a"),
            TaskSpec::new("c", "C").depends_on("b"),
        ];

        let result = DagHydrator::new().hydrate_from_specs(&specs);
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_task_executor() {
        let executor = TaskExecutor::new(30, false);
        let task = Task::new("test", "Test task")
            .with_metadata("command", serde_json::json!("echo hello"));

        // Note: This test requires a running shell
        let mut task_with_id = task;
        task_with_id.id = Some(TaskId::new(1));

        let result = executor.execute(&task_with_id).await;
        assert_eq!(result.task_id, TaskId::new(1));
        // Status depends on whether shell is available
    }
}
