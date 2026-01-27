//! Plugin management command for Cortex CLI.
//!
//! Provides plugin management functionality:
//! - List installed plugins
//! - Install plugins
//! - Remove plugins
//! - Enable/disable plugins
//! - Show plugin info

use anyhow::{Result, bail};
use clap::Parser;
use serde::Serialize;
use std::path::PathBuf;

/// Plugin CLI command.
#[derive(Debug, Parser)]
pub struct PluginCli {
    #[command(subcommand)]
    pub subcommand: PluginSubcommand,
}

/// Plugin subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum PluginSubcommand {
    /// List installed plugins
    #[command(visible_alias = "ls")]
    List(PluginListArgs),

    /// Install a plugin
    #[command(visible_alias = "add")]
    Install(PluginInstallArgs),

    /// Remove a plugin
    #[command(visible_aliases = ["rm", "uninstall"])]
    Remove(PluginRemoveArgs),

    /// Enable a plugin
    Enable(PluginEnableArgs),

    /// Disable a plugin
    Disable(PluginDisableArgs),

    /// Show plugin information
    #[command(visible_alias = "info")]
    Show(PluginShowArgs),
}

/// Arguments for plugin list command.
#[derive(Debug, Parser)]
pub struct PluginListArgs {
    /// Output as JSON
    #[arg(long)]
    pub json: bool,

    /// Show only enabled plugins
    #[arg(long)]
    pub enabled: bool,

    /// Show only disabled plugins
    #[arg(long)]
    pub disabled: bool,
}

/// Arguments for plugin install command.
#[derive(Debug, Parser)]
pub struct PluginInstallArgs {
    /// Plugin name or URL to install
    pub name: String,

    /// Plugin version (defaults to latest)
    #[arg(long, short = 'v')]
    pub version: Option<String>,

    /// Force reinstall if already installed
    #[arg(long, short = 'f')]
    pub force: bool,
}

/// Arguments for plugin remove command.
#[derive(Debug, Parser)]
pub struct PluginRemoveArgs {
    /// Plugin name to remove
    pub name: String,

    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    pub yes: bool,
}

/// Arguments for plugin enable command.
#[derive(Debug, Parser)]
pub struct PluginEnableArgs {
    /// Plugin name to enable
    pub name: String,
}

/// Arguments for plugin disable command.
#[derive(Debug, Parser)]
pub struct PluginDisableArgs {
    /// Plugin name to disable
    pub name: String,
}

/// Arguments for plugin show command.
#[derive(Debug, Parser)]
pub struct PluginShowArgs {
    /// Plugin name to show
    pub name: String,

    /// Output as JSON
    #[arg(long)]
    pub json: bool,
}

/// Plugin information for display.
#[derive(Debug, Serialize)]
struct PluginInfo {
    name: String,
    version: String,
    description: String,
    enabled: bool,
    path: PathBuf,
}

/// Get the plugins directory.
fn get_plugins_dir() -> PathBuf {
    dirs::home_dir()
        .map(|h| h.join(".cortex").join("plugins"))
        .unwrap_or_else(|| PathBuf::from(".cortex/plugins"))
}

impl PluginCli {
    /// Run the plugin command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            PluginSubcommand::List(args) => run_list(args).await,
            PluginSubcommand::Install(args) => run_install(args).await,
            PluginSubcommand::Remove(args) => run_remove(args).await,
            PluginSubcommand::Enable(args) => run_enable(args).await,
            PluginSubcommand::Disable(args) => run_disable(args).await,
            PluginSubcommand::Show(args) => run_show(args).await,
        }
    }
}

async fn run_list(args: PluginListArgs) -> Result<()> {
    let plugins_dir = get_plugins_dir();

    if !plugins_dir.exists() {
        if args.json {
            println!("[]");
        } else {
            println!("No plugins installed.");
            println!("\nPlugin directory: {}", plugins_dir.display());
            println!("Use 'cortex plugin install <name>' to install a plugin.");
        }
        return Ok(());
    }

    let mut plugins = Vec::new();

    // Scan plugins directory
    if let Ok(entries) = std::fs::read_dir(&plugins_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let manifest_path = path.join("plugin.toml");
                if manifest_path.exists() {
                    if let Ok(content) = std::fs::read_to_string(&manifest_path) {
                        if let Ok(manifest) = toml::from_str::<toml::Value>(&content) {
                            let name = manifest
                                .get("name")
                                .and_then(|v| v.as_str())
                                .unwrap_or_else(|| {
                                    path.file_name()
                                        .and_then(|n| n.to_str())
                                        .unwrap_or("unknown")
                                })
                                .to_string();

                            let version = manifest
                                .get("version")
                                .and_then(|v| v.as_str())
                                .unwrap_or("0.0.0")
                                .to_string();

                            let description = manifest
                                .get("description")
                                .and_then(|v| v.as_str())
                                .unwrap_or("")
                                .to_string();

                            let enabled = manifest
                                .get("enabled")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(true);

                            // Apply filters
                            if args.enabled && !enabled {
                                continue;
                            }
                            if args.disabled && enabled {
                                continue;
                            }

                            plugins.push(PluginInfo {
                                name,
                                version,
                                description,
                                enabled,
                                path,
                            });
                        }
                    }
                }
            }
        }
    }

    if args.json {
        println!("{}", serde_json::to_string_pretty(&plugins)?);
    } else if plugins.is_empty() {
        println!("No plugins installed.");
        println!("\nPlugin directory: {}", plugins_dir.display());
        println!("Use 'cortex plugin install <name>' to install a plugin.");
    } else {
        println!("Installed Plugins:");
        println!("{}", "-".repeat(60));
        for plugin in &plugins {
            let status = if plugin.enabled {
                "enabled"
            } else {
                "disabled"
            };
            println!("  {} v{} [{}]", plugin.name, plugin.version, status);
            if !plugin.description.is_empty() {
                println!("    {}", plugin.description);
            }
        }
        println!("\nTotal: {} plugin(s)", plugins.len());
    }

    Ok(())
}

async fn run_install(args: PluginInstallArgs) -> Result<()> {
    let plugins_dir = get_plugins_dir();

    // Create plugins directory if it doesn't exist
    if !plugins_dir.exists() {
        std::fs::create_dir_all(&plugins_dir)?;
    }

    let plugin_path = plugins_dir.join(&args.name);

    if plugin_path.exists() && !args.force {
        bail!(
            "Plugin '{}' is already installed. Use --force to reinstall.",
            args.name
        );
    }

    println!("Installing plugin: {}", args.name);
    if let Some(ref version) = args.version {
        println!("  Version: {}", version);
    }

    // For now, we support local directory installation or create a placeholder
    // In a full implementation, this would fetch from a plugin registry
    if std::path::Path::new(&args.name).exists() {
        // Install from local path
        let src_path = std::path::Path::new(&args.name);
        if src_path.is_dir() {
            // Copy directory
            copy_dir_recursive(src_path, &plugin_path)?;
            println!("Plugin installed from local directory.");
        } else {
            bail!("Source path is not a directory: {}", args.name);
        }
    } else {
        // Create placeholder plugin structure
        std::fs::create_dir_all(&plugin_path)?;

        let version = args.version.as_deref().unwrap_or("1.0.0");
        let manifest = format!(
            r#"# Plugin manifest
name = "{}"
version = "{}"
description = "Placeholder plugin - replace with actual implementation"
enabled = true
"#,
            args.name, version
        );

        std::fs::write(plugin_path.join("plugin.toml"), manifest)?;
        println!("Created placeholder plugin structure.");
        println!("Edit {} to configure your plugin.", plugin_path.display());
    }

    println!("Plugin '{}' installed successfully.", args.name);
    Ok(())
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(dst)?;

    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());

        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }

    Ok(())
}

async fn run_remove(args: PluginRemoveArgs) -> Result<()> {
    let plugins_dir = get_plugins_dir();
    let plugin_path = plugins_dir.join(&args.name);

    if !plugin_path.exists() {
        bail!("Plugin '{}' is not installed.", args.name);
    }

    if !args.yes {
        println!(
            "Are you sure you want to remove plugin '{}'? (y/N)",
            args.name
        );
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Aborted.");
            return Ok(());
        }
    }

    std::fs::remove_dir_all(&plugin_path)?;
    println!("Plugin '{}' removed successfully.", args.name);
    Ok(())
}

async fn run_enable(args: PluginEnableArgs) -> Result<()> {
    let plugins_dir = get_plugins_dir();
    let plugin_path = plugins_dir.join(&args.name);
    let manifest_path = plugin_path.join("plugin.toml");

    if !manifest_path.exists() {
        bail!("Plugin '{}' is not installed.", args.name);
    }

    let content = std::fs::read_to_string(&manifest_path)?;
    let mut manifest: toml::Value = toml::from_str(&content)?;

    if let Some(table) = manifest.as_table_mut() {
        table.insert("enabled".to_string(), toml::Value::Boolean(true));
    }

    std::fs::write(&manifest_path, toml::to_string_pretty(&manifest)?)?;
    println!("Plugin '{}' enabled.", args.name);
    Ok(())
}

async fn run_disable(args: PluginDisableArgs) -> Result<()> {
    let plugins_dir = get_plugins_dir();
    let plugin_path = plugins_dir.join(&args.name);
    let manifest_path = plugin_path.join("plugin.toml");

    if !manifest_path.exists() {
        bail!("Plugin '{}' is not installed.", args.name);
    }

    let content = std::fs::read_to_string(&manifest_path)?;
    let mut manifest: toml::Value = toml::from_str(&content)?;

    if let Some(table) = manifest.as_table_mut() {
        table.insert("enabled".to_string(), toml::Value::Boolean(false));
    }

    std::fs::write(&manifest_path, toml::to_string_pretty(&manifest)?)?;
    println!("Plugin '{}' disabled.", args.name);
    Ok(())
}

async fn run_show(args: PluginShowArgs) -> Result<()> {
    let plugins_dir = get_plugins_dir();
    let plugin_path = plugins_dir.join(&args.name);
    let manifest_path = plugin_path.join("plugin.toml");

    if !manifest_path.exists() {
        bail!("Plugin '{}' is not installed.", args.name);
    }

    let content = std::fs::read_to_string(&manifest_path)?;
    let manifest: toml::Value = toml::from_str(&content)?;

    if args.json {
        println!("{}", serde_json::to_string_pretty(&manifest)?);
    } else {
        println!("Plugin: {}", args.name);
        println!("{}", "-".repeat(40));

        if let Some(version) = manifest.get("version").and_then(|v| v.as_str()) {
            println!("  Version:     {}", version);
        }

        if let Some(description) = manifest.get("description").and_then(|v| v.as_str()) {
            println!("  Description: {}", description);
        }

        if let Some(enabled) = manifest.get("enabled").and_then(|v| v.as_bool()) {
            println!("  Enabled:     {}", enabled);
        }

        if let Some(author) = manifest.get("author").and_then(|v| v.as_str()) {
            println!("  Author:      {}", author);
        }

        println!("  Path:        {}", plugin_path.display());
    }

    Ok(())
}
