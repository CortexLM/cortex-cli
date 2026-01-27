//! Cache management command for Cortex CLI.
//!
//! Provides cache management functionality:
//! - Show cache size and location
//! - Clear cache data
//! - List cached items

use anyhow::Result;
use clap::Parser;
use serde::Serialize;
use std::path::PathBuf;

/// Cache CLI command.
#[derive(Debug, Parser)]
pub struct CacheCli {
    #[command(subcommand)]
    pub subcommand: Option<CacheSubcommand>,
}

/// Cache subcommands.
#[derive(Debug, clap::Subcommand)]
pub enum CacheSubcommand {
    /// Show cache information and statistics
    #[command(visible_alias = "info")]
    Show(CacheShowArgs),

    /// Clear all or part of the cache
    Clear(CacheClearArgs),

    /// Show cache size
    Size(CacheSizeArgs),

    /// List cached items
    #[command(visible_alias = "ls")]
    List(CacheListArgs),
}

/// Arguments for cache show command.
#[derive(Debug, Parser)]
pub struct CacheShowArgs {
    /// Output as JSON
    #[arg(long)]
    pub json: bool,
}

/// Arguments for cache clear command.
#[derive(Debug, Parser)]
pub struct CacheClearArgs {
    /// Clear only model cache
    #[arg(long)]
    pub models: bool,

    /// Clear only response cache
    #[arg(long)]
    pub responses: bool,

    /// Clear only update check cache
    #[arg(long)]
    pub updates: bool,

    /// Skip confirmation prompt
    #[arg(long, short = 'y')]
    pub yes: bool,

    /// Dry run - show what would be deleted without actually deleting
    #[arg(long)]
    pub dry_run: bool,
}

/// Arguments for cache size command.
#[derive(Debug, Parser)]
pub struct CacheSizeArgs {
    /// Output as JSON
    #[arg(long)]
    pub json: bool,
}

/// Arguments for cache list command.
#[derive(Debug, Parser)]
pub struct CacheListArgs {
    /// Output as JSON
    #[arg(long)]
    pub json: bool,

    /// Maximum number of items to show
    #[arg(long, short = 'n', default_value = "50")]
    pub limit: usize,
}

/// Cache statistics.
#[derive(Debug, Serialize)]
struct CacheStats {
    cache_dir: PathBuf,
    exists: bool,
    total_size_bytes: u64,
    total_size_human: String,
    item_count: usize,
    categories: Vec<CacheCategory>,
}

/// Cache category stats.
#[derive(Debug, Serialize)]
struct CacheCategory {
    name: String,
    path: PathBuf,
    size_bytes: u64,
    size_human: String,
    item_count: usize,
}

/// Get the cache directory.
fn get_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .map(|c| c.join("cortex"))
        .unwrap_or_else(|| {
            dirs::home_dir()
                .map(|h| h.join(".cache").join("cortex"))
                .unwrap_or_else(|| PathBuf::from(".cache/cortex"))
        })
}

/// Calculate directory size recursively.
fn dir_size(path: &PathBuf) -> u64 {
    let mut total = 0;
    if path.is_dir() {
        if let Ok(entries) = std::fs::read_dir(path) {
            for entry in entries.flatten() {
                let entry_path = entry.path();
                if entry_path.is_dir() {
                    total += dir_size(&entry_path);
                } else if let Ok(meta) = entry.metadata() {
                    total += meta.len();
                }
            }
        }
    } else if let Ok(meta) = std::fs::metadata(path) {
        total = meta.len();
    }
    total
}

/// Count items in a directory.
fn count_items(path: &PathBuf) -> usize {
    if !path.exists() {
        return 0;
    }
    std::fs::read_dir(path)
        .map(|entries| entries.count())
        .unwrap_or(0)
}

/// Format bytes as human-readable string.
fn format_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

impl CacheCli {
    /// Run the cache command.
    pub async fn run(self) -> Result<()> {
        match self.subcommand {
            None => run_show(CacheShowArgs { json: false }).await,
            Some(CacheSubcommand::Show(args)) => run_show(args).await,
            Some(CacheSubcommand::Clear(args)) => run_clear(args).await,
            Some(CacheSubcommand::Size(args)) => run_size(args).await,
            Some(CacheSubcommand::List(args)) => run_list(args).await,
        }
    }
}

async fn run_show(args: CacheShowArgs) -> Result<()> {
    let cache_dir = get_cache_dir();
    let exists = cache_dir.exists();

    // Define cache categories
    let category_names = [
        ("models", "models"),
        ("responses", "responses"),
        ("updates", "updates"),
        ("logs", "logs"),
        ("temp", "temp"),
    ];

    let mut categories = Vec::new();
    let mut total_size = 0u64;
    let mut total_items = 0usize;

    for (name, subdir) in category_names {
        let path = cache_dir.join(subdir);
        let size = if path.exists() { dir_size(&path) } else { 0 };
        let items = count_items(&path);

        total_size += size;
        total_items += items;

        categories.push(CacheCategory {
            name: name.to_string(),
            path,
            size_bytes: size,
            size_human: format_size(size),
            item_count: items,
        });
    }

    let stats = CacheStats {
        cache_dir: cache_dir.clone(),
        exists,
        total_size_bytes: total_size,
        total_size_human: format_size(total_size),
        item_count: total_items,
        categories,
    };

    if args.json {
        println!("{}", serde_json::to_string_pretty(&stats)?);
        return Ok(());
    }

    println!("Cache Information");
    println!("{}", "=".repeat(50));
    println!("  Location: {}", stats.cache_dir.display());
    println!("  Exists:   {}", if stats.exists { "yes" } else { "no" });
    println!("  Total Size: {}", stats.total_size_human);
    println!("  Total Items: {}", stats.item_count);

    if exists && !stats.categories.is_empty() {
        println!();
        println!("Categories:");
        println!("{}", "-".repeat(40));
        for cat in &stats.categories {
            if cat.size_bytes > 0 || cat.item_count > 0 {
                println!(
                    "  {:<12} {:>10}  ({} items)",
                    cat.name, cat.size_human, cat.item_count
                );
            }
        }
    }

    println!();
    println!("Use 'cortex cache clear' to clear the cache.");

    Ok(())
}

async fn run_clear(args: CacheClearArgs) -> Result<()> {
    let cache_dir = get_cache_dir();

    if !cache_dir.exists() {
        println!("Cache directory does not exist. Nothing to clear.");
        return Ok(());
    }

    // Determine what to clear
    let clear_all = !args.models && !args.responses && !args.updates;

    let mut to_clear: Vec<(&str, PathBuf)> = Vec::new();

    if clear_all || args.models {
        to_clear.push(("models", cache_dir.join("models")));
    }
    if clear_all || args.responses {
        to_clear.push(("responses", cache_dir.join("responses")));
    }
    if clear_all || args.updates {
        to_clear.push(("updates", cache_dir.join("updates")));
    }
    if clear_all {
        to_clear.push(("logs", cache_dir.join("logs")));
        to_clear.push(("temp", cache_dir.join("temp")));
    }

    // Calculate size to be cleared
    let mut total_to_clear = 0u64;
    for (_, path) in &to_clear {
        if path.exists() {
            total_to_clear += dir_size(path);
        }
    }

    if total_to_clear == 0 {
        println!("Cache is already empty. Nothing to clear.");
        return Ok(());
    }

    // Show what will be cleared
    if args.dry_run {
        println!("Dry run - would clear:");
        for (name, path) in &to_clear {
            if path.exists() {
                let size = dir_size(path);
                println!("  {} ({}) - {}", name, format_size(size), path.display());
            }
        }
        println!("\nTotal: {}", format_size(total_to_clear));
        return Ok(());
    }

    // Confirm
    if !args.yes {
        println!(
            "This will clear {} of cached data.",
            format_size(total_to_clear)
        );
        println!("Are you sure? (y/N)");
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Aborted.");
            return Ok(());
        }
    }

    // Clear
    let mut cleared = 0u64;
    for (name, path) in &to_clear {
        if path.exists() {
            let size = dir_size(path);
            if let Err(e) = std::fs::remove_dir_all(path) {
                eprintln!("Warning: Failed to clear {}: {}", name, e);
            } else {
                cleared += size;
                println!("Cleared {} ({})", name, format_size(size));
            }
        }
    }

    println!("\nTotal cleared: {}", format_size(cleared));

    Ok(())
}

async fn run_size(args: CacheSizeArgs) -> Result<()> {
    let cache_dir = get_cache_dir();

    let size = if cache_dir.exists() {
        dir_size(&cache_dir)
    } else {
        0
    };

    if args.json {
        let output = serde_json::json!({
            "size_bytes": size,
            "size_human": format_size(size),
            "cache_dir": cache_dir.display().to_string(),
        });
        println!("{}", serde_json::to_string_pretty(&output)?);
    } else {
        println!("{}", format_size(size));
    }

    Ok(())
}

async fn run_list(args: CacheListArgs) -> Result<()> {
    let cache_dir = get_cache_dir();

    if !cache_dir.exists() {
        if args.json {
            println!("[]");
        } else {
            println!("Cache is empty.");
        }
        return Ok(());
    }

    // Collect all cached items
    let mut items: Vec<serde_json::Value> = Vec::new();

    fn collect_items(
        dir: &PathBuf,
        prefix: &str,
        items: &mut Vec<serde_json::Value>,
        limit: usize,
    ) {
        if items.len() >= limit {
            return;
        }
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                if items.len() >= limit {
                    break;
                }
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let full_name = if prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{}/{}", prefix, name)
                };

                if path.is_dir() {
                    collect_items(&path, &full_name, items, limit);
                } else if let Ok(meta) = entry.metadata() {
                    items.push(serde_json::json!({
                        "name": full_name,
                        "size": meta.len(),
                        "size_human": format_size(meta.len()),
                    }));
                }
            }
        }
    }

    collect_items(&cache_dir, "", &mut items, args.limit);

    if args.json {
        println!("{}", serde_json::to_string_pretty(&items)?);
    } else if items.is_empty() {
        println!("Cache is empty.");
    } else {
        println!("Cached Items ({}):", items.len());
        println!("{}", "-".repeat(60));
        for item in &items {
            let name = item["name"].as_str().unwrap_or("");
            let size = item["size_human"].as_str().unwrap_or("");
            println!("  {:>10}  {}", size, name);
        }
        if items.len() >= args.limit {
            println!("\n  ... (showing first {} items)", args.limit);
        }
    }

    Ok(())
}
