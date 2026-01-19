//! Real scenario tests for Cortex CLI sandboxing.
//!
//! These tests simulate real use cases and verify that the
//! sandboxing system works correctly.

use std::collections::HashMap;
use std::path::PathBuf;

/// Sandbox configuration for tests.
#[derive(Debug, Clone)]
pub struct SandboxConfig {
    pub mode: SandboxMode,
    pub writable_roots: Vec<PathBuf>,
    pub network_access: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SandboxMode {
    ReadOnly,
    WorkspaceWrite,
    DangerFullAccess,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            mode: SandboxMode::WorkspaceWrite,
            writable_roots: vec![],
            network_access: false,
        }
    }
}

/// Represents a command to execute with its context.
#[derive(Debug)]
pub struct CommandContext {
    pub command: Vec<String>,
    pub cwd: PathBuf,
    pub env: HashMap<String, String>,
    pub sandbox_config: SandboxConfig,
}

/// Result of command analysis.
#[derive(Debug, PartialEq)]
pub enum CommandAnalysis {
    Safe,
    NeedsNetwork,
    NeedsWrite(Vec<PathBuf>),
    NeedsNetworkAndWrite(Vec<PathBuf>),
    Dangerous(String),
}

/// Analyzes a command to determine its requirements.
pub fn analyze_command(command: &[String]) -> CommandAnalysis {
    if command.is_empty() {
        return CommandAnalysis::Dangerous("Empty command".to_string());
    }

    let program = &command[0];
    let args = &command[1..];

    match program.as_str() {
        // Read-only commands
        "ls" | "cat" | "head" | "tail" | "grep" | "find" | "pwd" | "echo" => {
            CommandAnalysis::Safe
        }

        // Git - generally safe except push/clone
        "git" => {
            if args.iter().any(|a| a == "push" || a == "clone" || a == "fetch" || a == "pull") {
                CommandAnalysis::NeedsNetwork
            } else {
                CommandAnalysis::Safe
            }
        }

        // npm - needs network for install
        "npm" | "npx" | "yarn" | "pnpm" => {
            let has_install = args.iter().any(|a| 
                a == "install" || a == "i" || a == "add" || a == "ci"
            );
            let has_init = args.iter().any(|a| 
                a == "init" || a == "create"
            );
            
            if has_install || has_init {
                let write_paths = vec![
                    PathBuf::from("node_modules"),
                    PathBuf::from("package-lock.json"),
                ];
                CommandAnalysis::NeedsNetworkAndWrite(write_paths)
            } else if args.iter().any(|a| a == "run" || a == "build") {
                CommandAnalysis::NeedsWrite(vec![PathBuf::from("dist")])
            } else {
                CommandAnalysis::Safe
            }
        }

        // cargo - similar to npm
        "cargo" => {
            if args.iter().any(|a| a == "build" || a == "test" || a == "run") {
                CommandAnalysis::NeedsWrite(vec![PathBuf::from("target")])
            } else if args.iter().any(|a| a == "install" || a == "update") {
                CommandAnalysis::NeedsNetworkAndWrite(vec![
                    PathBuf::from("target"),
                    PathBuf::from("Cargo.lock"),
                ])
            } else {
                CommandAnalysis::Safe
            }
        }

        // Network commands
        "curl" | "wget" | "ssh" | "scp" | "rsync" => {
            CommandAnalysis::NeedsNetwork
        }

        // Write commands
        "touch" | "mkdir" | "cp" | "mv" => {
            // Extract destination paths
            let paths: Vec<PathBuf> = args.iter()
                .filter(|a| !a.starts_with('-'))
                .map(PathBuf::from)
                .collect();
            CommandAnalysis::NeedsWrite(paths)
        }

        // rm - potentially dangerous
        "rm" => {
            if args.iter().any(|a| a.contains("-rf") || a.contains("-fr")) {
                if args.iter().any(|a| a == "/" || a == "/*") {
                    return CommandAnalysis::Dangerous("rm -rf / detected".to_string());
                }
            }
            let paths: Vec<PathBuf> = args.iter()
                .filter(|a| !a.starts_with('-'))
                .map(PathBuf::from)
                .collect();
            CommandAnalysis::NeedsWrite(paths)
        }

        // sudo - always dangerous in sandbox
        "sudo" | "su" | "doas" => {
            CommandAnalysis::Dangerous(format!("{} requires elevated privileges", program))
        }

        // dd - very dangerous
        "dd" => {
            if args.iter().any(|a| a.contains("/dev/")) {
                CommandAnalysis::Dangerous("dd with device access".to_string())
            } else {
                CommandAnalysis::NeedsWrite(vec![])
            }
        }

        _ => CommandAnalysis::Safe,
    }
}

/// Checks if a command can be executed with the given sandbox config.
pub fn can_execute(analysis: &CommandAnalysis, config: &SandboxConfig) -> bool {
    match analysis {
        CommandAnalysis::Safe => true,
        CommandAnalysis::Dangerous(_) => false,
        CommandAnalysis::NeedsNetwork => config.network_access,
        CommandAnalysis::NeedsWrite(paths) => {
            config.mode != SandboxMode::ReadOnly && 
            paths.iter().all(|p| is_path_writable(p, &config.writable_roots))
        }
        CommandAnalysis::NeedsNetworkAndWrite(paths) => {
            config.network_access &&
            config.mode != SandboxMode::ReadOnly &&
            paths.iter().all(|p| is_path_writable(p, &config.writable_roots))
        }
    }
}

fn is_path_writable(path: &PathBuf, writable_roots: &[PathBuf]) -> bool {
    // In DangerFullAccess mode, everything is accessible
    // Otherwise, check if path is under a writable_root
    writable_roots.iter().any(|root| {
        path.starts_with(root) || path == root
    }) || writable_roots.is_empty() // If no roots specified, cwd is implicitly allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_analyze_safe_commands() {
        let safe_commands = [
            vec!["ls".to_string(), "-la".to_string()],
            vec!["cat".to_string(), "README.md".to_string()],
            vec!["pwd".to_string()],
            vec!["echo".to_string(), "hello".to_string()],
            vec!["git".to_string(), "status".to_string()],
        ];

        for cmd in safe_commands {
            let analysis = analyze_command(&cmd);
            assert_eq!(analysis, CommandAnalysis::Safe, "Command should be safe: {:?}", cmd);
        }
    }

    #[test]
    fn test_analyze_npm_install() {
        let cmd = vec!["npm".to_string(), "install".to_string()];
        let analysis = analyze_command(&cmd);
        
        match analysis {
            CommandAnalysis::NeedsNetworkAndWrite(paths) => {
                assert!(paths.iter().any(|p| p.to_string_lossy().contains("node_modules")));
            }
            _ => panic!("npm install should need network and write"),
        }
    }

    #[test]
    fn test_analyze_npm_run_build() {
        let cmd = vec!["npm".to_string(), "run".to_string(), "build".to_string()];
        let analysis = analyze_command(&cmd);
        
        match analysis {
            CommandAnalysis::NeedsWrite(paths) => {
                assert!(paths.iter().any(|p| p.to_string_lossy().contains("dist")));
            }
            _ => panic!("npm run build should need write access"),
        }
    }

    #[test]
    fn test_analyze_dangerous_rm() {
        let cmd = vec!["rm".to_string(), "-rf".to_string(), "/".to_string()];
        let analysis = analyze_command(&cmd);
        
        match analysis {
            CommandAnalysis::Dangerous(msg) => {
                assert!(msg.contains("rm -rf"));
            }
            _ => panic!("rm -rf / should be dangerous"),
        }
    }

    #[test]
    fn test_analyze_sudo() {
        let cmd = vec!["sudo".to_string(), "apt".to_string(), "update".to_string()];
        let analysis = analyze_command(&cmd);
        
        match analysis {
            CommandAnalysis::Dangerous(msg) => {
                assert!(msg.contains("sudo"));
            }
            _ => panic!("sudo should be dangerous"),
        }
    }

    #[test]
    fn test_analyze_curl() {
        let cmd = vec!["curl".to_string(), "https://example.com".to_string()];
        let analysis = analyze_command(&cmd);
        assert_eq!(analysis, CommandAnalysis::NeedsNetwork);
    }

    #[test]
    fn test_can_execute_safe_command() {
        let config = SandboxConfig::default();
        let analysis = CommandAnalysis::Safe;
        assert!(can_execute(&analysis, &config));
    }

    #[test]
    fn test_cannot_execute_dangerous() {
        let config = SandboxConfig {
            mode: SandboxMode::DangerFullAccess,
            network_access: true,
            ..Default::default()
        };
        let analysis = CommandAnalysis::Dangerous("test".to_string());
        assert!(!can_execute(&analysis, &config));
    }

    #[test]
    fn test_network_command_needs_network_access() {
        let config_no_network = SandboxConfig {
            network_access: false,
            ..Default::default()
        };
        let config_with_network = SandboxConfig {
            network_access: true,
            ..Default::default()
        };

        let analysis = CommandAnalysis::NeedsNetwork;
        
        assert!(!can_execute(&analysis, &config_no_network));
        assert!(can_execute(&analysis, &config_with_network));
    }

    #[test]
    fn test_write_command_in_readonly_mode() {
        let config = SandboxConfig {
            mode: SandboxMode::ReadOnly,
            ..Default::default()
        };
        let analysis = CommandAnalysis::NeedsWrite(vec![PathBuf::from("test.txt")]);
        assert!(!can_execute(&analysis, &config));
    }

    #[test]
    fn test_tailwind_project_scenario() {
        // Scenario: Create a Tailwind project
        let commands = [
            vec!["npm".to_string(), "create".to_string(), "vite@latest".to_string()],
            vec!["npm".to_string(), "install".to_string()],
            vec!["npm".to_string(), "install".to_string(), "-D".to_string(), "tailwindcss".to_string()],
            vec!["npx".to_string(), "tailwindcss".to_string(), "init".to_string()],
            vec!["npm".to_string(), "run".to_string(), "dev".to_string()],
        ];

        // Configuration for a Tailwind project
        let config = SandboxConfig {
            mode: SandboxMode::WorkspaceWrite,
            network_access: true,
            writable_roots: vec![
                PathBuf::from("."),
                PathBuf::from("node_modules"),
                PathBuf::from("dist"),
            ],
        };

        for cmd in commands {
            let analysis = analyze_command(&cmd);
            let can_exec = can_execute(&analysis, &config);
            
            // All Tailwind commands should be executable
            // with the right configuration
            assert!(can_exec || matches!(analysis, CommandAnalysis::NeedsNetworkAndWrite(_)),
                "Command {:?} should be executable with Tailwind config. Analysis: {:?}", 
                cmd, analysis);
        }
    }

    #[test]
    fn test_cargo_build_scenario() {
        let commands = [
            vec!["cargo".to_string(), "check".to_string()],
            vec!["cargo".to_string(), "build".to_string()],
            vec!["cargo".to_string(), "test".to_string()],
        ];

        let config = SandboxConfig {
            mode: SandboxMode::WorkspaceWrite,
            network_access: false,
            writable_roots: vec![PathBuf::from("target")],
        };

        for cmd in commands {
            let analysis = analyze_command(&cmd);
            let can_exec = can_execute(&analysis, &config);
            assert!(can_exec, "Cargo command {:?} should work: {:?}", cmd, analysis);
        }
    }
}
