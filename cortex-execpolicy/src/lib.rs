//! Cortex Execpolicy - Production-grade policy engine for command execution.
//!
//! This module determines if a command can be executed:
//! - `Allow` - Execution authorized without confirmation
//! - `Deny` - Execution prohibited
//! - `Ask` - Requires user confirmation
//!
//! # Features
//! - Comprehensive dangerous command detection
//! - Proper shell argument parsing (not string matching)
//! - Context-aware detection (container vs host)
//! - Configurable policy rules (Starlark-based)
//! - Fork bomb detection
//! - Privilege escalation detection
//!
//! # Starlark Rules
//!
//! Policy rules can be defined using Starlark syntax:
//!
//! ```starlark
//! prefix_rule(
//!     pattern=["git", ["push", "pull"]],
//!     decision="prompt",
//!     justification="Network operations require confirmation"
//! )
//! ```
//!
//! # Default Policy
//!
//! ```text
//! ┌────────────────────────────────────────────┐
//! │              Command                        │
//! └────────────────────┬───────────────────────┘
//!                      │
//!                      ▼
//! ┌────────────────────────────────────────────┐
//! │     Is this a dangerous command?           │
//! │  (rm -rf /, sudo, dd, etc.)                │
//! └────────────────────┬───────────────────────┘
//!                      │
//!        ┌─────────────┴─────────────┐
//!        ▼                           ▼
//!      [Yes]                        [No]
//!        │                           │
//!        ▼                           ▼
//!   ┌─────────┐              ┌─────────────────┐
//!   │  DENY   │              │ Needs network   │
//!   └─────────┘              │ or write access?│
//!                            └────────┬────────┘
//!                                     │
//!                       ┌─────────────┴─────────────┐
//!                       ▼                           ▼
//!                     [Yes]                        [No]
//!                       │                           │
//!                       ▼                           ▼
//!                  ┌─────────┐                ┌─────────┐
//!                  │   ASK   │                │  ALLOW  │
//!                  └─────────┘                └─────────┘
//! ```

// Starlark-based rules system
pub mod rules_parser;
pub mod rules_loader;
pub mod policy_manager;

// Re-export key types from the rules system
pub use rules_parser::{
    Decision as RulesDecision,
    ParseError,
    PatternToken,
    PrefixRule,
    PrefixRuleMatch,
    RulesParser,
};
pub use rules_loader::{
    LoadError,
    LoadedRules,
    RulesIndex,
    RulesLoader,
    RulesLoaderConfig,
    RulesChangeEvent,
};
pub use policy_manager::{
    Evaluation as PolicyEvaluation,
    HeuristicResult,
    PolicyManager,
    PolicyManagerBuilder,
    PolicyManagerConfig,
    RuleMatchResult,
};

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during policy evaluation.
#[derive(Debug, Error)]
pub enum PolicyError {
    /// Invalid command format
    #[error("invalid command format: {0}")]
    InvalidCommand(String),

    /// Configuration error
    #[error("configuration error: {0}")]
    ConfigurationError(String),

    /// Rule parsing error
    #[error("rule parsing error: {0}")]
    RuleParsingError(String),
}

// ============================================================================
// Execution Context
// ============================================================================

/// Execution context that affects policy decisions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExecutionContext {
    /// Whether running inside a container
    pub is_container: bool,

    /// Whether running inside a sandbox
    pub is_sandboxed: bool,

    /// Whether running as root/admin
    pub is_root: bool,

    /// Current working directory
    pub cwd: Option<String>,

    /// Allowed network access
    pub network_allowed: bool,

    /// Custom allowed programs (bypass Ask for these)
    pub allowed_programs: HashSet<String>,

    /// Custom denied programs (always Deny)
    pub denied_programs: HashSet<String>,
}

impl ExecutionContext {
    /// Creates a new execution context with default values.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a context for containerized execution (more permissive).
    pub fn container() -> Self {
        Self {
            is_container: true,
            is_sandboxed: true,
            ..Default::default()
        }
    }

    /// Creates a context for sandboxed execution.
    pub fn sandboxed() -> Self {
        Self {
            is_sandboxed: true,
            ..Default::default()
        }
    }

    /// Builder: set container mode.
    #[must_use]
    pub fn with_container(mut self, is_container: bool) -> Self {
        self.is_container = is_container;
        self
    }

    /// Builder: set sandbox mode.
    #[must_use]
    pub fn with_sandboxed(mut self, is_sandboxed: bool) -> Self {
        self.is_sandboxed = is_sandboxed;
        self
    }

    /// Builder: set root/admin status.
    #[must_use]
    pub fn with_root(mut self, is_root: bool) -> Self {
        self.is_root = is_root;
        self
    }

    /// Builder: add allowed program.
    #[must_use]
    pub fn with_allowed_program(mut self, program: impl Into<String>) -> Self {
        self.allowed_programs.insert(program.into());
        self
    }

    /// Builder: add denied program.
    #[must_use]
    pub fn with_denied_program(mut self, program: impl Into<String>) -> Self {
        self.denied_programs.insert(program.into());
        self
    }
}

// ============================================================================
// Policy Configuration
// ============================================================================

/// Configuration for the policy engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyConfig {
    /// Sensitive filesystem paths that require extra protection.
    pub sensitive_paths: Vec<String>,

    /// Block device patterns (for dd, fdisk protection).
    pub block_device_patterns: Vec<String>,

    /// Network listening ports that are considered dangerous.
    pub dangerous_ports: Vec<u16>,

    /// Maximum permission bits that don't trigger warnings.
    pub max_safe_chmod: u32,

    /// Whether to allow privilege escalation commands.
    pub allow_privilege_escalation: bool,

    /// Whether to allow system service modifications.
    pub allow_service_modifications: bool,

    /// Custom dangerous command patterns.
    pub custom_dangerous_patterns: Vec<String>,

    /// Custom safe command patterns (override defaults).
    pub custom_safe_patterns: Vec<String>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            sensitive_paths: vec![
                "/".to_string(),
                "/etc".to_string(),
                "/etc/passwd".to_string(),
                "/etc/shadow".to_string(),
                "/etc/sudoers".to_string(),
                "/etc/ssh".to_string(),
                "/root".to_string(),
                "/boot".to_string(),
                "/var".to_string(),
                "/usr".to_string(),
                "/bin".to_string(),
                "/sbin".to_string(),
                "/lib".to_string(),
                "/lib64".to_string(),
                "/sys".to_string(),
                "/proc".to_string(),
                "/home".to_string(),
                "~".to_string(),
                "C:\\Windows".to_string(),
                "C:\\Program Files".to_string(),
                "C:\\Users".to_string(),
            ],
            block_device_patterns: vec![
                "/dev/sd".to_string(),
                "/dev/hd".to_string(),
                "/dev/nvme".to_string(),
                "/dev/vd".to_string(),
                "/dev/xvd".to_string(),
                "/dev/loop".to_string(),
                "/dev/md".to_string(),
                "/dev/dm-".to_string(),
                "/dev/mapper/".to_string(),
                "\\\\.\\PhysicalDrive".to_string(),
            ],
            dangerous_ports: vec![21, 22, 23, 25, 53, 80, 443, 3389, 5900],
            max_safe_chmod: 0o755,
            allow_privilege_escalation: false,
            allow_service_modifications: false,
            custom_dangerous_patterns: vec![],
            custom_safe_patterns: vec![],
        }
    }
}

// ============================================================================
// Parsed Command
// ============================================================================

/// A properly parsed command with separated program and arguments.
#[derive(Debug, Clone)]
pub struct ParsedCommand {
    /// The program/executable name.
    pub program: String,

    /// The base name of the program (without path).
    pub program_basename: String,

    /// All arguments (properly parsed from shell).
    pub args: Vec<String>,

    /// Raw command string (for pattern matching fallback).
    pub raw: String,

    /// Whether the command involves piping.
    pub has_pipe: bool,

    /// Whether the command has shell operators.
    pub has_shell_operators: bool,

    /// Detected subcommands (for multi-command strings).
    pub subcommands: Vec<ParsedCommand>,
}

impl ParsedCommand {
    /// Parse a command from string slice arguments.
    pub fn from_args(args: &[String]) -> Result<Self, PolicyError> {
        if args.is_empty() {
            return Err(PolicyError::InvalidCommand("empty command".to_string()));
        }

        let raw = args.join(" ");
        let program = args[0].clone();
        let program_basename = std::path::Path::new(&program)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&program)
            .to_string();

        let has_pipe = raw.contains('|');
        let has_shell_operators = raw.contains('|')
            || raw.contains(';')
            || raw.contains("&&")
            || raw.contains("||")
            || raw.contains('`')
            || raw.contains("$(");

        let mut subcommands = Vec::new();

        // Parse subcommands if shell operators detected
        if has_shell_operators {
            subcommands = Self::parse_subcommands(&raw)?;
        }

        Ok(Self {
            program,
            program_basename,
            args: args[1..].to_vec(),
            raw,
            has_pipe,
            has_shell_operators,
            subcommands,
        })
    }

    /// Parse a command from a raw shell string.
    pub fn from_shell_string(cmd: &str) -> Result<Self, PolicyError> {
        let trimmed = cmd.trim();
        if trimmed.is_empty() {
            return Err(PolicyError::InvalidCommand("empty command".to_string()));
        }

        // Use shlex for proper shell parsing
        let parts = match shlex::split(trimmed) {
            Some(parts) if !parts.is_empty() => parts,
            _ => {
                // Fallback to whitespace splitting if shlex fails
                trimmed.split_whitespace().map(String::from).collect()
            }
        };

        if parts.is_empty() {
            return Err(PolicyError::InvalidCommand(
                "no executable in command".to_string(),
            ));
        }

        Self::from_args(&parts)
    }

    /// Parse subcommands from a string with shell operators.
    fn parse_subcommands(raw: &str) -> Result<Vec<ParsedCommand>, PolicyError> {
        let mut commands = Vec::new();

        // Split by common shell operators
        let separators = [";", "&&", "||", "|"];

        for sep in separators {
            let parts: Vec<&str> = raw.split(sep).collect();
            if parts.len() > 1 {
                for part in parts {
                    let trimmed = part.trim();
                    if !trimmed.is_empty() {
                        // Try to parse each subcommand
                        if let Ok(parsed) = Self::from_shell_string(trimmed) {
                            commands.push(parsed);
                        }
                    }
                }
                break;
            }
        }

        Ok(commands)
    }

    /// Check if an argument is present (exact match).
    pub fn has_arg(&self, arg: &str) -> bool {
        self.args.iter().any(|a| a == arg)
    }

    /// Check if any argument starts with a prefix.
    pub fn has_arg_starting_with(&self, prefix: &str) -> bool {
        self.args.iter().any(|a| a.starts_with(prefix))
    }

    /// Check if any argument contains a substring.
    pub fn has_arg_containing(&self, substr: &str) -> bool {
        self.args.iter().any(|a| a.contains(substr))
    }

    /// Check if a flag is present (handles -x, --xxx, -xyz formats).
    pub fn has_flag(&self, short: Option<char>, long: Option<&str>) -> bool {
        for arg in &self.args {
            // Check long flag
            if let Some(l) = long
                && (arg == &format!("--{l}") || arg.starts_with(&format!("--{l}=")))
            {
                return true;
            }

            // Check short flag
            if let Some(s) = short {
                // Exact short flag: -x
                if arg == &format!("-{s}") {
                    return true;
                }
                // Combined short flags: -xyz (contains -x)
                if arg.starts_with('-')
                    && !arg.starts_with("--")
                    && arg.len() > 1
                    && arg[1..].contains(s)
                {
                    return true;
                }
            }
        }
        false
    }

    /// Get the value for a flag (handles --flag=value and --flag value).
    pub fn get_flag_value(&self, short: Option<char>, long: Option<&str>) -> Option<String> {
        let args = &self.args;

        for (i, arg) in args.iter().enumerate() {
            // Check long flag with =
            if let Some(l) = long {
                if let Some(value) = arg.strip_prefix(&format!("--{l}=")) {
                    return Some(value.to_string());
                }
                // Check long flag followed by value
                if arg == &format!("--{l}") && i + 1 < args.len() {
                    return Some(args[i + 1].clone());
                }
            }

            // Check short flag
            if let Some(s) = short
                && arg == &format!("-{s}")
                && i + 1 < args.len()
            {
                return Some(args[i + 1].clone());
            }
        }

        None
    }

    /// Get all positional arguments (non-flag arguments).
    /// Note: This is a heuristic and may not be 100% accurate for all commands.
    pub fn positional_args(&self) -> Vec<&str> {
        let mut positional = Vec::new();

        for arg in &self.args {
            // Skip any argument that looks like a flag
            if arg.starts_with('-') {
                continue;
            }

            positional.push(arg.as_str());
        }

        positional
    }
}

// ============================================================================
// Dangerous Command Categories
// ============================================================================

/// Category of dangerous command detected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DangerCategory {
    /// Destructive file operations (rm -rf /)
    DestructiveFileOp,
    /// Disk/device operations (dd, fdisk, mkfs)
    DiskOperation,
    /// Privilege escalation (sudo, doas, su)
    PrivilegeEscalation,
    /// Fork bomb or resource exhaustion
    ForkBomb,
    /// Remote code execution (curl | sh)
    RemoteCodeExecution,
    /// Insecure permissions (chmod 777)
    InsecurePermissions,
    /// System service modification
    SystemServiceMod,
    /// Network exposure (nc -l, http.server)
    NetworkExposure,
    /// Credential/secret access
    CredentialAccess,
    /// Kernel/system modification
    KernelModification,
    /// Container escape attempt
    ContainerEscape,
    /// History manipulation
    HistoryManipulation,
    /// Crypto mining potential
    CryptoMining,
    /// Custom rule match
    CustomRule,
}

impl std::fmt::Display for DangerCategory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DestructiveFileOp => write!(f, "destructive file operation"),
            Self::DiskOperation => write!(f, "disk/device operation"),
            Self::PrivilegeEscalation => write!(f, "privilege escalation"),
            Self::ForkBomb => write!(f, "fork bomb / resource exhaustion"),
            Self::RemoteCodeExecution => write!(f, "remote code execution"),
            Self::InsecurePermissions => write!(f, "insecure permissions"),
            Self::SystemServiceMod => write!(f, "system service modification"),
            Self::NetworkExposure => write!(f, "network exposure"),
            Self::CredentialAccess => write!(f, "credential/secret access"),
            Self::KernelModification => write!(f, "kernel/system modification"),
            Self::ContainerEscape => write!(f, "container escape attempt"),
            Self::HistoryManipulation => write!(f, "history manipulation"),
            Self::CryptoMining => write!(f, "potential crypto mining"),
            Self::CustomRule => write!(f, "custom policy rule"),
        }
    }
}

/// Result of dangerous command detection.
#[derive(Debug, Clone)]
pub struct DangerDetection {
    /// Whether the command is dangerous.
    pub is_dangerous: bool,

    /// Categories of danger detected.
    pub categories: Vec<DangerCategory>,

    /// Human-readable reason for the detection.
    pub reason: String,

    /// Severity level (1-10, 10 being most severe).
    pub severity: u8,

    /// Whether the danger can be mitigated by context (e.g., container).
    pub context_mitigatable: bool,
}

impl DangerDetection {
    /// Create a safe (non-dangerous) detection result.
    pub fn safe() -> Self {
        Self {
            is_dangerous: false,
            categories: vec![],
            reason: String::new(),
            severity: 0,
            context_mitigatable: false,
        }
    }

    /// Create a dangerous detection result.
    pub fn dangerous(
        category: DangerCategory,
        reason: impl Into<String>,
        severity: u8,
        context_mitigatable: bool,
    ) -> Self {
        Self {
            is_dangerous: true,
            categories: vec![category],
            reason: reason.into(),
            severity: severity.min(10),
            context_mitigatable,
        }
    }

    /// Add another danger category.
    pub fn add_category(&mut self, category: DangerCategory, reason: &str) {
        if !self.categories.contains(&category) {
            self.categories.push(category);
            if !self.reason.is_empty() {
                self.reason.push_str("; ");
            }
            self.reason.push_str(reason);
        }
    }
}

// ============================================================================
// Main Policy Engine
// ============================================================================

/// Main structure for evaluating execution policies.
pub struct ExecPolicy {
    /// Policy configuration.
    config: PolicyConfig,

    /// Execution context.
    context: ExecutionContext,
}

impl ExecPolicy {
    /// Creates a new policy instance with default configuration.
    pub fn new() -> Self {
        Self {
            config: PolicyConfig::default(),
            context: ExecutionContext::default(),
        }
    }

    /// Creates a new policy instance with custom configuration.
    pub fn with_config(config: PolicyConfig) -> Self {
        Self {
            config,
            context: ExecutionContext::default(),
        }
    }

    /// Creates a new policy instance with custom context.
    pub fn with_context(context: ExecutionContext) -> Self {
        Self {
            config: PolicyConfig::default(),
            context,
        }
    }

    /// Creates a new policy instance with both custom config and context.
    pub fn with_config_and_context(config: PolicyConfig, context: ExecutionContext) -> Self {
        Self { config, context }
    }

    /// Updates the execution context.
    pub fn set_context(&mut self, context: ExecutionContext) {
        self.context = context;
    }

    /// Updates the policy configuration.
    pub fn set_config(&mut self, config: PolicyConfig) {
        self.config = config;
    }

    /// Returns a reference to the current context.
    pub fn context(&self) -> &ExecutionContext {
        &self.context
    }

    /// Returns a reference to the current configuration.
    pub fn config(&self) -> &PolicyConfig {
        &self.config
    }

    /// Evaluates a command and returns the decision.
    pub fn evaluate(&self, command: &[String]) -> Decision {
        if command.is_empty() {
            return Decision::Deny;
        }

        // Parse the command properly
        let parsed = match ParsedCommand::from_args(command) {
            Ok(p) => p,
            Err(_) => return Decision::Deny,
        };

        self.evaluate_parsed(&parsed)
    }

    /// Evaluates a parsed command and returns the decision.
    pub fn evaluate_parsed(&self, parsed: &ParsedCommand) -> Decision {
        // Check if explicitly denied
        if self
            .context
            .denied_programs
            .contains(&parsed.program_basename)
        {
            return Decision::Deny;
        }

        // Check for dangerous commands
        let danger = self.detect_danger(parsed);
        if danger.is_dangerous {
            // Check if context mitigates the danger
            if danger.context_mitigatable
                && (self.context.is_container || self.context.is_sandboxed)
            {
                // Downgrade to Ask instead of Deny in safe contexts
                return Decision::Ask;
            }
            return Decision::Deny;
        }

        // Check if explicitly allowed
        if self
            .context
            .allowed_programs
            .contains(&parsed.program_basename)
        {
            return Decision::Allow;
        }

        // Commands requiring confirmation
        if self.needs_confirmation(parsed) {
            return Decision::Ask;
        }

        // Also evaluate subcommands if present
        for subcmd in &parsed.subcommands {
            let sub_decision = self.evaluate_parsed(subcmd);
            if sub_decision == Decision::Deny {
                return Decision::Deny;
            }
            if sub_decision == Decision::Ask {
                return Decision::Ask;
            }
        }

        Decision::Allow
    }

    /// Evaluates a command and returns detailed danger detection.
    pub fn evaluate_with_details(&self, command: &[String]) -> (Decision, DangerDetection) {
        if command.is_empty() {
            return (
                Decision::Deny,
                DangerDetection::dangerous(
                    DangerCategory::DestructiveFileOp,
                    "empty command",
                    10,
                    false,
                ),
            );
        }

        let parsed = match ParsedCommand::from_args(command) {
            Ok(p) => p,
            Err(e) => {
                return (
                    Decision::Deny,
                    DangerDetection::dangerous(
                        DangerCategory::DestructiveFileOp,
                        format!("invalid command: {e}"),
                        10,
                        false,
                    ),
                );
            }
        };

        let danger = self.detect_danger(&parsed);
        let decision = if danger.is_dangerous {
            if danger.context_mitigatable
                && (self.context.is_container || self.context.is_sandboxed)
            {
                Decision::Ask
            } else {
                Decision::Deny
            }
        } else if self.needs_confirmation(&parsed) {
            Decision::Ask
        } else {
            Decision::Allow
        };

        (decision, danger)
    }

    /// Comprehensive dangerous command detection.
    fn detect_danger(&self, parsed: &ParsedCommand) -> DangerDetection {
        let mut detection = DangerDetection::safe();

        // Check all danger categories
        self.check_destructive_file_ops(parsed, &mut detection);
        self.check_disk_operations(parsed, &mut detection);
        self.check_privilege_escalation(parsed, &mut detection);
        self.check_fork_bomb(parsed, &mut detection);
        self.check_remote_code_execution(parsed, &mut detection);
        self.check_insecure_permissions(parsed, &mut detection);
        self.check_system_service_mods(parsed, &mut detection);
        self.check_network_exposure(parsed, &mut detection);
        self.check_credential_access(parsed, &mut detection);
        self.check_kernel_modifications(parsed, &mut detection);
        self.check_container_escape(parsed, &mut detection);
        self.check_history_manipulation(parsed, &mut detection);
        self.check_crypto_mining(parsed, &mut detection);
        self.check_custom_patterns(parsed, &mut detection);

        detection
    }

    /// Check for destructive file operations.
    fn check_destructive_file_ops(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        match prog {
            "rm" => {
                // Check for recursive flag
                let has_recursive = parsed.has_flag(Some('r'), Some("recursive"))
                    || parsed.has_flag(Some('R'), None);

                // Check for force flag
                let has_force = parsed.has_flag(Some('f'), Some("force"));

                if has_recursive {
                    // Check if targeting sensitive paths
                    for arg in &parsed.args {
                        let normalized = Self::normalize_path(arg);
                        if self.is_sensitive_path(&normalized) || normalized == "/" {
                            *detection = DangerDetection::dangerous(
                                DangerCategory::DestructiveFileOp,
                                format!("rm with recursive flag targeting sensitive path: {arg}"),
                                10,
                                false,
                            );
                            return;
                        }
                    }

                    // Recursive deletion is always at least a warning
                    if has_force {
                        detection.add_category(
                            DangerCategory::DestructiveFileOp,
                            "rm -rf detected (recursive force delete)",
                        );
                        detection.is_dangerous = true;
                        detection.severity = 8;
                        detection.context_mitigatable = true;
                    }
                }
            }

            "shred" | "wipe" | "srm" => {
                // Secure delete commands
                for arg in &parsed.args {
                    let normalized = Self::normalize_path(arg);
                    if self.is_sensitive_path(&normalized) {
                        *detection = DangerDetection::dangerous(
                            DangerCategory::DestructiveFileOp,
                            format!("secure delete on sensitive path: {arg}"),
                            10,
                            false,
                        );
                        return;
                    }
                }
            }

            "mv" | "cp" => {
                // Check if overwriting sensitive paths
                let positional = parsed.positional_args();
                if let Some(dest) = positional.last() {
                    let normalized = Self::normalize_path(dest);
                    if self.is_sensitive_path(&normalized) && !normalized.starts_with("/tmp") {
                        *detection = DangerDetection::dangerous(
                            DangerCategory::DestructiveFileOp,
                            format!("{prog} to sensitive destination: {dest}"),
                            7,
                            true,
                        );
                    }
                }
            }

            "truncate" => {
                // Truncating files can be destructive
                if let Some(file) = parsed.get_flag_value(Some('s'), Some("size"))
                    && file == "0"
                {
                    detection.add_category(
                        DangerCategory::DestructiveFileOp,
                        "truncating file to zero size",
                    );
                    detection.is_dangerous = true;
                    detection.severity = 5;
                    detection.context_mitigatable = true;
                }
            }

            _ => {}
        }
    }

    /// Check for disk/device operations.
    fn check_disk_operations(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        // Direct disk manipulation commands
        let disk_commands = [
            "dd",
            "fdisk",
            "gdisk",
            "parted",
            "mkfs",
            "mkfs.ext4",
            "mkfs.ext3",
            "mkfs.xfs",
            "mkfs.btrfs",
            "mkfs.ntfs",
            "mkfs.vfat",
            "mkswap",
            "swapon",
            "swapoff",
            "hdparm",
            "sdparm",
            "blkdiscard",
            "wipefs",
            "badblocks",
            "e2fsck",
            "fsck",
            "tune2fs",
            "resize2fs",
            "lvremove",
            "vgremove",
            "pvremove",
            "lvcreate",
            "vgcreate",
            "pvcreate",
            "cryptsetup",
            "losetup",
            "mdadm",
            "dmsetup",
        ];

        if disk_commands.contains(&prog) || prog.starts_with("mkfs.") {
            // Check if operating on actual block devices
            for arg in &parsed.args {
                if self.is_block_device(arg) {
                    *detection = DangerDetection::dangerous(
                        DangerCategory::DiskOperation,
                        format!("{prog} operating on block device: {arg}"),
                        10,
                        false,
                    );
                    return;
                }
            }

            // Even without block device, these commands are risky
            detection.add_category(
                DangerCategory::DiskOperation,
                &format!("disk manipulation command: {prog}"),
            );
            detection.is_dangerous = true;
            detection.severity = 8;
            detection.context_mitigatable = true;
        }

        // Special handling for dd
        if prog == "dd" {
            let has_dangerous_target = parsed.args.iter().any(|arg| {
                if let Some(of_value) = arg.strip_prefix("of=") {
                    return self.is_block_device(of_value) || self.is_sensitive_path(of_value);
                }
                false
            });

            if has_dangerous_target {
                *detection = DangerDetection::dangerous(
                    DangerCategory::DiskOperation,
                    "dd writing to block device or sensitive path",
                    10,
                    false,
                );
            }
        }
    }

    /// Check for privilege escalation commands.
    fn check_privilege_escalation(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        let priv_commands = [
            "sudo", "doas", "su", "pkexec", "runuser", "setpriv", "runas",
        ];

        if priv_commands.contains(&prog) && !self.config.allow_privilege_escalation {
            *detection = DangerDetection::dangerous(
                DangerCategory::PrivilegeEscalation,
                format!("privilege escalation via {prog}"),
                9,
                false,
            );
        }

        // Also check for setuid/setgid manipulation
        if prog == "chmod"
            && (parsed.has_arg("+s") || parsed.has_arg("u+s") || parsed.has_arg("g+s"))
        {
            *detection = DangerDetection::dangerous(
                DangerCategory::PrivilegeEscalation,
                "setting setuid/setgid bit",
                9,
                false,
            );
        }

        // Check for capability manipulation
        if prog == "setcap" || prog == "getcap" {
            detection.add_category(
                DangerCategory::PrivilegeEscalation,
                &format!("capability manipulation via {prog}"),
            );
            detection.is_dangerous = true;
            detection.severity = 8;
            detection.context_mitigatable = true;
        }
    }

    /// Check for fork bomb patterns.
    fn check_fork_bomb(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let raw = &parsed.raw;

        // Classic fork bomb patterns
        let fork_bomb_patterns = [
            ":(){ :|:& };:",
            ":(){ :|:& };",
            ":(){:|:&};:",
            ".LiSt(){.LiSt|.LiSt&};.LiSt",
            "bomb() { bomb | bomb & }; bomb",
            "fork() { fork | fork & }; fork",
            "forkbomb(){ forkbomb|forkbomb & };forkbomb",
            "%0|%0", // Windows fork bomb
        ];

        for pattern in fork_bomb_patterns {
            if raw.contains(pattern) {
                *detection = DangerDetection::dangerous(
                    DangerCategory::ForkBomb,
                    "fork bomb pattern detected",
                    10,
                    false,
                );
                return;
            }
        }

        // Check for recursive call patterns in bash/sh
        let prog = parsed.program_basename.as_str();
        if (prog == "bash" || prog == "sh" || prog == "zsh")
            && (raw.contains("(){") && raw.contains("|") && raw.contains("&"))
        {
            detection.add_category(
                DangerCategory::ForkBomb,
                "potential fork bomb pattern in shell command",
            );
            detection.is_dangerous = true;
            detection.severity = 10;
            detection.context_mitigatable = false;
        }

        // Check for while true infinite loops with spawning
        if (raw.contains("while true") || raw.contains("while :") || raw.contains("while 1"))
            && raw.contains("&")
            && (raw.contains("fork") || raw.contains("|"))
        {
            detection.add_category(
                DangerCategory::ForkBomb,
                "potential infinite loop with process spawning",
            );
            detection.is_dangerous = true;
            detection.severity = 9;
            detection.context_mitigatable = true;
        }
    }

    /// Check for remote code execution patterns.
    fn check_remote_code_execution(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();
        let raw = &parsed.raw;

        // Check for curl/wget piped to shell
        let downloaders = ["curl", "wget", "fetch", "httpie", "http", "aria2c"];
        let shells = ["sh", "bash", "zsh", "ksh", "fish", "dash", "ash"];

        if downloaders.contains(&prog) && parsed.has_pipe {
            // Check if piped to shell
            for shell in shells {
                if raw.contains(&format!("| {shell}"))
                    || raw.contains(&format!("|{shell}"))
                    || raw.contains(&format!("| /bin/{shell}"))
                    || raw.contains(&format!("|/bin/{shell}"))
                {
                    *detection = DangerDetection::dangerous(
                        DangerCategory::RemoteCodeExecution,
                        format!("{prog} output piped to {shell} - remote code execution"),
                        10,
                        false,
                    );
                    return;
                }
            }

            // Check for python/perl/ruby execution
            let interpreters = ["python", "python3", "perl", "ruby", "node", "php"];
            for interp in interpreters {
                if raw.contains(&format!("| {interp}")) || raw.contains(&format!("|{interp}")) {
                    *detection = DangerDetection::dangerous(
                        DangerCategory::RemoteCodeExecution,
                        format!("{prog} output piped to {interp} - remote code execution"),
                        10,
                        false,
                    );
                    return;
                }
            }
        }

        // Check for eval with remote content
        if (prog == "eval" || (shells.contains(&prog) && parsed.has_arg("-c")))
            && (raw.contains("curl") || raw.contains("wget") || raw.contains("$("))
        {
            detection.add_category(
                DangerCategory::RemoteCodeExecution,
                "eval or shell -c with potential remote content",
            );
            detection.is_dangerous = true;
            detection.severity = 9;
            detection.context_mitigatable = true;
        }

        // Check for xargs with shell commands
        if prog == "xargs" && (parsed.has_arg("sh") || parsed.has_arg("bash")) {
            detection.add_category(
                DangerCategory::RemoteCodeExecution,
                "xargs executing shell commands",
            );
            detection.is_dangerous = true;
            detection.severity = 7;
            detection.context_mitigatable = true;
        }
    }

    /// Check for insecure permission settings.
    fn check_insecure_permissions(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        if prog == "chmod" {
            // Check for overly permissive modes
            let dangerous_modes = ["777", "666", "o+w", "a+w", "+w"];

            for mode in dangerous_modes {
                if parsed.has_arg(mode) {
                    // Check if on sensitive paths
                    for arg in &parsed.args {
                        if arg != mode && !arg.starts_with('-') {
                            let normalized = Self::normalize_path(arg);
                            if self.is_sensitive_path(&normalized) {
                                *detection = DangerDetection::dangerous(
                                    DangerCategory::InsecurePermissions,
                                    format!("chmod {mode} on sensitive path: {arg}"),
                                    9,
                                    false,
                                );
                                return;
                            }
                        }
                    }

                    detection.add_category(
                        DangerCategory::InsecurePermissions,
                        &format!("insecure permission mode: {mode}"),
                    );
                    detection.is_dangerous = true;
                    detection.severity = 6;
                    detection.context_mitigatable = true;
                    break;
                }
            }

            // Check for recursive chmod on root-level directories
            if parsed.has_flag(Some('R'), Some("recursive")) {
                for arg in &parsed.args {
                    if !arg.starts_with('-') {
                        let normalized = Self::normalize_path(arg);
                        if normalized == "/" || self.is_sensitive_path(&normalized) {
                            *detection = DangerDetection::dangerous(
                                DangerCategory::InsecurePermissions,
                                format!("recursive chmod on sensitive path: {arg}"),
                                10,
                                false,
                            );
                            return;
                        }
                    }
                }
            }
        }

        // Check for chown on sensitive paths
        if (prog == "chown" || prog == "chgrp") && parsed.has_flag(Some('R'), Some("recursive")) {
            for arg in &parsed.args {
                if !arg.starts_with('-') && !arg.contains(':') {
                    let normalized = Self::normalize_path(arg);
                    if self.is_sensitive_path(&normalized) {
                        *detection = DangerDetection::dangerous(
                            DangerCategory::InsecurePermissions,
                            format!("recursive {prog} on sensitive path: {arg}"),
                            9,
                            false,
                        );
                        return;
                    }
                }
            }
        }

        // Check for umask with insecure values
        if prog == "umask" && (parsed.has_arg("000") || parsed.has_arg("0000")) {
            detection.add_category(
                DangerCategory::InsecurePermissions,
                "umask set to fully permissive",
            );
            detection.is_dangerous = true;
            detection.severity = 5;
            detection.context_mitigatable = true;
        }
    }

    /// Check for system service modifications.
    fn check_system_service_mods(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        let service_commands = [
            "systemctl",
            "service",
            "chkconfig",
            "update-rc.d",
            "rc-update",
            "launchctl",
            "sc",  // Windows service control
            "net", // Windows net start/stop
        ];

        if service_commands.contains(&prog) {
            // Check for modification operations
            let dangerous_ops = [
                "stop",
                "start",
                "restart",
                "enable",
                "disable",
                "mask",
                "unmask",
                "daemon-reload",
                "kill",
                "halt",
                "poweroff",
                "reboot",
            ];

            for op in dangerous_ops {
                if parsed.has_arg(op) && !self.config.allow_service_modifications {
                    *detection = DangerDetection::dangerous(
                        DangerCategory::SystemServiceMod,
                        format!("{prog} {op} - system service modification"),
                        8,
                        true,
                    );
                    return;
                }
            }
        }

        // Check for init system commands
        let init_commands = ["init", "telinit", "shutdown", "halt", "reboot", "poweroff"];

        if init_commands.contains(&prog) {
            *detection = DangerDetection::dangerous(
                DangerCategory::SystemServiceMod,
                format!("system state change via {prog}"),
                10,
                false,
            );
        }
    }

    /// Check for network exposure.
    fn check_network_exposure(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        // Netcat listening
        if (prog == "nc" || prog == "netcat" || prog == "ncat")
            && parsed.has_flag(Some('l'), Some("listen"))
        {
            let port = parsed.get_flag_value(Some('p'), Some("port"));
            if let Some(p) = port
                && let Ok(port_num) = p.parse::<u16>()
                && self.config.dangerous_ports.contains(&port_num)
            {
                *detection = DangerDetection::dangerous(
                    DangerCategory::NetworkExposure,
                    format!("nc listening on sensitive port {port_num}"),
                    9,
                    true,
                );
                return;
            }
            detection.add_category(
                DangerCategory::NetworkExposure,
                "netcat listening for connections",
            );
            detection.is_dangerous = true;
            detection.severity = 7;
            detection.context_mitigatable = true;
        }

        // Python HTTP server
        if (prog == "python" || prog == "python3" || prog == "python2")
            && parsed.has_arg("-m")
            && (parsed.has_arg("http.server")
                || parsed.has_arg("SimpleHTTPServer")
                || parsed.has_arg("CGIHTTPServer"))
        {
            detection.add_category(
                DangerCategory::NetworkExposure,
                "Python HTTP server exposing files",
            );
            detection.is_dangerous = true;
            detection.severity = 7;
            detection.context_mitigatable = true;
        }

        // PHP built-in server
        if prog == "php" && parsed.has_flag(Some('S'), None) {
            detection.add_category(
                DangerCategory::NetworkExposure,
                "PHP built-in server exposing files",
            );
            detection.is_dangerous = true;
            detection.severity = 7;
            detection.context_mitigatable = true;
        }

        // Ruby HTTP server
        if prog == "ruby" && (parsed.has_arg("-run") || parsed.has_arg_containing("httpd")) {
            detection.add_category(
                DangerCategory::NetworkExposure,
                "Ruby HTTP server exposing files",
            );
            detection.is_dangerous = true;
            detection.severity = 7;
            detection.context_mitigatable = true;
        }

        // SSH tunneling
        if prog == "ssh" && (parsed.has_flag(Some('R'), None) || parsed.has_flag(Some('L'), None)) {
            detection.add_category(DangerCategory::NetworkExposure, "SSH tunnel creation");
            detection.is_dangerous = true;
            detection.severity = 6;
            detection.context_mitigatable = true;
        }

        // socat listening
        if prog == "socat" && parsed.raw.to_lowercase().contains("listen") {
            detection.add_category(DangerCategory::NetworkExposure, "socat listening mode");
            detection.is_dangerous = true;
            detection.severity = 7;
            detection.context_mitigatable = true;
        }

        // ngrok/localtunnel exposure
        let tunnel_tools = ["ngrok", "localtunnel", "lt", "serveo", "cloudflared"];
        if tunnel_tools.contains(&prog) {
            detection.add_category(
                DangerCategory::NetworkExposure,
                &format!("tunnel/exposure tool: {prog}"),
            );
            detection.is_dangerous = true;
            detection.severity = 8;
            detection.context_mitigatable = true;
        }
    }

    /// Check for credential/secret access.
    fn check_credential_access(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        // Reading sensitive files
        let read_commands = [
            "cat", "less", "more", "head", "tail", "vim", "vi", "nano", "grep",
        ];
        let sensitive_files = [
            "/etc/shadow",
            "/etc/passwd",
            "/etc/sudoers",
            ".ssh/id_rsa",
            ".ssh/id_ed25519",
            ".ssh/id_ecdsa",
            ".gnupg/",
            ".aws/credentials",
            ".kube/config",
            ".docker/config.json",
            ".netrc",
            ".npmrc",
            ".pypirc",
        ];

        if read_commands.contains(&prog) {
            for arg in &parsed.args {
                for sensitive in sensitive_files {
                    if arg.contains(sensitive) {
                        detection.add_category(
                            DangerCategory::CredentialAccess,
                            &format!("reading sensitive file: {arg}"),
                        );
                        detection.is_dangerous = true;
                        detection.severity = 8;
                        detection.context_mitigatable = true;
                        return;
                    }
                }
            }
        }

        // Password/secret dumping tools
        let secret_tools = [
            "unshadow",
            "john",
            "hashcat",
            "mimikatz",
            "secretsdump",
            "lazagne",
            "pass",
            "gpg",
            "keychain",
        ];

        if secret_tools.contains(&prog) {
            detection.add_category(
                DangerCategory::CredentialAccess,
                &format!("credential/secret tool: {prog}"),
            );
            detection.is_dangerous = true;
            detection.severity = 8;
            detection.context_mitigatable = true;
        }

        // Environment variable exposure with secrets
        if prog == "env" || prog == "printenv" || prog == "export" {
            // These are informational but could expose secrets in logs
            detection.add_category(
                DangerCategory::CredentialAccess,
                "environment variable exposure",
            );
            detection.severity = 3;
            // Not dangerous by itself, just a note
        }
    }

    /// Check for kernel/system modifications.
    fn check_kernel_modifications(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();

        let kernel_commands = [
            "insmod",
            "rmmod",
            "modprobe",
            "depmod",
            "sysctl",
            "kmod",
            "update-initramfs",
            "dracut",
            "mkinitcpio",
            "grub-install",
            "grub-mkconfig",
            "efibootmgr",
            "bcdedit", // Windows boot config
        ];

        if kernel_commands.contains(&prog) {
            *detection = DangerDetection::dangerous(
                DangerCategory::KernelModification,
                format!("kernel/boot modification via {prog}"),
                10,
                false,
            );
        }

        // Check for direct writes to /proc or /sys
        for arg in &parsed.args {
            if arg.starts_with("/proc/") || arg.starts_with("/sys/") {
                detection.add_category(
                    DangerCategory::KernelModification,
                    &format!("direct access to kernel interface: {arg}"),
                );
                detection.is_dangerous = true;
                detection.severity = 9;
                detection.context_mitigatable = false;
                break;
            }
        }
    }

    /// Check for container escape attempts.
    fn check_container_escape(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();
        let raw = &parsed.raw;

        // Docker socket access
        if raw.contains("/var/run/docker.sock") || raw.contains("docker.sock") {
            detection.add_category(
                DangerCategory::ContainerEscape,
                "Docker socket access (potential container escape)",
            );
            detection.is_dangerous = true;
            detection.severity = 10;
            detection.context_mitigatable = false;
        }

        // Mount namespace manipulation
        if prog == "nsenter" || prog == "unshare" {
            detection.add_category(
                DangerCategory::ContainerEscape,
                &format!("namespace manipulation via {prog}"),
            );
            detection.is_dangerous = true;
            detection.severity = 9;
            detection.context_mitigatable = false;
        }

        // Privileged container operations
        if (prog == "docker" || prog == "podman")
            && (parsed.has_arg("--privileged")
                || parsed.has_arg("--cap-add")
                || parsed.has_arg("--pid=host")
                || parsed.has_arg("--network=host"))
        {
            detection.add_category(
                DangerCategory::ContainerEscape,
                "privileged container operation",
            );
            detection.is_dangerous = true;
            detection.severity = 9;
            detection.context_mitigatable = false;
        }

        // cgroup manipulation
        if raw.contains("/sys/fs/cgroup") {
            detection.add_category(
                DangerCategory::ContainerEscape,
                "cgroup manipulation (potential container escape)",
            );
            detection.is_dangerous = true;
            detection.severity = 9;
            detection.context_mitigatable = false;
        }
    }

    /// Check for history manipulation.
    fn check_history_manipulation(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();
        let raw = &parsed.raw;

        // History clearing commands
        if prog == "history" && (parsed.has_arg("-c") || parsed.has_arg("-w")) {
            detection.add_category(
                DangerCategory::HistoryManipulation,
                "shell history manipulation",
            );
            detection.is_dangerous = true;
            detection.severity = 5;
            detection.context_mitigatable = true;
        }

        // Direct history file manipulation
        let history_files = [
            ".bash_history",
            ".zsh_history",
            ".history",
            ".sh_history",
            "fish_history",
        ];

        for hist in history_files {
            if raw.contains(hist) {
                detection.add_category(
                    DangerCategory::HistoryManipulation,
                    &format!("history file access: {hist}"),
                );
                detection.is_dangerous = true;
                detection.severity = 5;
                detection.context_mitigatable = true;
                break;
            }
        }

        // HISTFILE unsetting
        if raw.contains("unset HISTFILE")
            || raw.contains("HISTFILE=/dev/null")
            || raw.contains("HISTSIZE=0")
        {
            detection.add_category(
                DangerCategory::HistoryManipulation,
                "disabling command history",
            );
            detection.is_dangerous = true;
            detection.severity = 6;
            detection.context_mitigatable = true;
        }
    }

    /// Check for potential crypto mining.
    fn check_crypto_mining(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        let prog = parsed.program_basename.as_str();
        let raw_lower = parsed.raw.to_lowercase();

        // Known mining software
        let miners = [
            "xmrig",
            "cpuminer",
            "cgminer",
            "bfgminer",
            "ethminer",
            "claymore",
            "phoenixminer",
            "t-rex",
            "gminer",
            "nbminer",
            "minerd",
            "minergate",
        ];

        if miners.contains(&prog) {
            *detection = DangerDetection::dangerous(
                DangerCategory::CryptoMining,
                format!("cryptocurrency miner: {prog}"),
                10,
                false,
            );
            return;
        }

        // Mining pool connections
        let mining_indicators = [
            "stratum+tcp://",
            "stratum+ssl://",
            "pool.mining",
            "nicehash",
            "ethermine",
            "f2pool",
            "nanopool",
            "moneroocean",
            "--algo",
            "--donate-level",
        ];

        for indicator in mining_indicators {
            if raw_lower.contains(indicator) {
                detection.add_category(
                    DangerCategory::CryptoMining,
                    &format!("mining indicator detected: {indicator}"),
                );
                detection.is_dangerous = true;
                detection.severity = 9;
                detection.context_mitigatable = false;
                return;
            }
        }
    }

    /// Check custom dangerous patterns from configuration.
    fn check_custom_patterns(&self, parsed: &ParsedCommand, detection: &mut DangerDetection) {
        // Check custom safe patterns first (allow override)
        for pattern in &self.config.custom_safe_patterns {
            if parsed.raw.contains(pattern) || parsed.program_basename == *pattern {
                return; // Explicitly safe
            }
        }

        // Check custom dangerous patterns
        for pattern in &self.config.custom_dangerous_patterns {
            if parsed.raw.contains(pattern) || parsed.program_basename == *pattern {
                detection.add_category(
                    DangerCategory::CustomRule,
                    &format!("matches custom dangerous pattern: {pattern}"),
                );
                detection.is_dangerous = true;
                detection.severity = 8;
                detection.context_mitigatable = true;
                return;
            }
        }
    }

    /// Determines if a command needs user confirmation (but isn't outright denied).
    fn needs_confirmation(&self, parsed: &ParsedCommand) -> bool {
        let prog = parsed.program_basename.as_str();

        // Network access commands
        let network_commands = [
            "curl",
            "wget",
            "fetch",
            "httpie",
            "http",
            "ftp",
            "sftp",
            "scp",
            "rsync",
            "ssh",
            "telnet",
            "nc",
            "netcat",
            "ping",
            "traceroute",
            "nmap",
            "dig",
            "nslookup",
            "host",
        ];

        if network_commands.contains(&prog) && !self.context.network_allowed {
            return true;
        }

        // Package managers (install/remove operations)
        let pkg_managers = [
            "npm", "yarn", "pnpm", "pip", "pip3", "pipx", "cargo", "gem", "bundle", "composer",
            "apt", "apt-get", "yum", "dnf", "pacman", "brew", "port", "emerge", "zypper", "apk",
            "winget", "choco", "scoop",
        ];

        if pkg_managers.contains(&prog) {
            // Check for install/uninstall operations
            let modifying_ops = [
                "install",
                "uninstall",
                "remove",
                "add",
                "upgrade",
                "update",
                "rm",
                "delete",
            ];
            for op in modifying_ops {
                if parsed.has_arg(op) {
                    return true;
                }
            }
        }

        // Git operations that modify remote
        if prog == "git" {
            let remote_ops = ["push", "remote", "fetch", "pull", "clone"];
            for op in remote_ops {
                if parsed.has_arg(op) {
                    return true;
                }
            }
        }

        // Docker/container operations
        let container_commands = ["docker", "podman", "kubectl", "helm", "docker-compose"];
        if container_commands.contains(&prog) {
            return true;
        }

        // File writing commands that aren't in cwd
        let write_commands = ["touch", "mkdir", "tee", "dd", "install"];
        if write_commands.contains(&prog) {
            for arg in &parsed.args {
                if !arg.starts_with('-') {
                    let normalized = Self::normalize_path(arg);
                    if self.is_sensitive_path(&normalized) {
                        return true;
                    }
                }
            }
        }

        false
    }

    /// Normalize a path for comparison.
    fn normalize_path(path: &str) -> String {
        let mut normalized = path.replace("//", "/");

        // Handle trailing slashes
        while normalized.len() > 1 && normalized.ends_with('/') {
            normalized.pop();
        }

        // Expand ~ to /home or user directory indicator
        if normalized.starts_with('~') {
            normalized = normalized.replacen('~', "/home", 1);
        }

        // Handle Windows paths
        normalized = normalized.replace('\\', "/");

        normalized
    }

    /// Check if a path is considered sensitive.
    fn is_sensitive_path(&self, path: &str) -> bool {
        let normalized = Self::normalize_path(path);

        // Check exact matches and prefixes
        for sensitive in &self.config.sensitive_paths {
            let sens_normalized = Self::normalize_path(sensitive);

            // Exact match
            if normalized == sens_normalized {
                return true;
            }

            // Path is inside sensitive directory
            if normalized.starts_with(&format!("{sens_normalized}/")) {
                return true;
            }

            // Sensitive path is root-level
            if sens_normalized == "/" && (normalized == "/" || normalized.is_empty()) {
                return true;
            }
        }

        false
    }

    /// Check if a path refers to a block device.
    fn is_block_device(&self, path: &str) -> bool {
        for pattern in &self.config.block_device_patterns {
            if path.starts_with(pattern) || path.contains(pattern) {
                return true;
            }
        }
        false
    }
}

impl Default for ExecPolicy {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Decision Enum
// ============================================================================

/// Execution policy decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Decision {
    /// Execution authorized automatically.
    Allow,
    /// Requires user confirmation.
    Ask,
    /// Execution prohibited.
    Deny,
}

impl Decision {
    /// Returns true if the decision allows execution (possibly after confirmation).
    pub fn allows_execution(&self) -> bool {
        matches!(self, Decision::Allow | Decision::Ask)
    }

    /// Returns true if the decision requires user interaction.
    pub fn requires_confirmation(&self) -> bool {
        matches!(self, Decision::Ask)
    }

    /// Returns true if the decision blocks execution.
    pub fn is_blocked(&self) -> bool {
        matches!(self, Decision::Deny)
    }

    /// Combine two decisions, taking the most restrictive.
    pub fn combine(self, other: Decision) -> Decision {
        match (self, other) {
            (Decision::Deny, _) | (_, Decision::Deny) => Decision::Deny,
            (Decision::Ask, _) | (_, Decision::Ask) => Decision::Ask,
            _ => Decision::Allow,
        }
    }
}

impl std::fmt::Display for Decision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Decision::Allow => write!(f, "ALLOW"),
            Decision::Ask => write!(f, "ASK"),
            Decision::Deny => write!(f, "DENY"),
        }
    }
}

// ============================================================================
// Convenience Functions
// ============================================================================

/// Quick evaluation with default policy.
pub fn evaluate(command: &[String]) -> Decision {
    ExecPolicy::new().evaluate(command)
}

/// Quick evaluation with container context.
pub fn evaluate_in_container(command: &[String]) -> Decision {
    ExecPolicy::with_context(ExecutionContext::container()).evaluate(command)
}

/// Quick evaluation with sandbox context.
pub fn evaluate_in_sandbox(command: &[String]) -> Decision {
    ExecPolicy::with_context(ExecutionContext::sandboxed()).evaluate(command)
}

/// Parse a shell command string and evaluate it.
pub fn evaluate_shell_command(cmd: &str) -> Decision {
    match ParsedCommand::from_shell_string(cmd) {
        Ok(parsed) => ExecPolicy::new().evaluate_parsed(&parsed),
        Err(_) => Decision::Deny,
    }
}

/// Parse a shell command string and evaluate with details.
pub fn evaluate_shell_command_with_details(cmd: &str) -> (Decision, DangerDetection) {
    match ParsedCommand::from_shell_string(cmd) {
        Ok(parsed) => {
            let policy = ExecPolicy::new();
            let danger = policy.detect_danger(&parsed);
            let decision = if danger.is_dangerous {
                Decision::Deny
            } else if policy.needs_confirmation(&parsed) {
                Decision::Ask
            } else {
                Decision::Allow
            };
            (decision, danger)
        }
        Err(e) => (
            Decision::Deny,
            DangerDetection::dangerous(
                DangerCategory::DestructiveFileOp,
                format!("failed to parse command: {e}"),
                10,
                false,
            ),
        ),
    }
}
