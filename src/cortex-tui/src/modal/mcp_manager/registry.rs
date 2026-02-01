//! MCP Registry
//!
//! Contains predefined MCP server configurations from the registry.

/// Get list of available servers from registry
pub fn get_registry_servers() -> Vec<(&'static str, &'static str)> {
    vec![
        ("filesystem", "File system operations and management"),
        ("github", "GitHub API integration for repos and issues"),
        ("postgres", "PostgreSQL database queries and management"),
        ("sqlite", "SQLite database operations"),
        ("brave-search", "Brave Search API for web searches"),
        ("google-maps", "Google Maps API integration"),
        ("slack", "Slack workspace integration"),
        ("memory", "Persistent memory storage"),
        ("fetch", "HTTP fetch operations"),
        ("puppeteer", "Browser automation with Puppeteer"),
        ("sequential-thinking", "Step-by-step reasoning"),
        ("time", "Time and timezone utilities"),
    ]
}

/// Get the command and args for a registry server
pub fn get_registry_server_config(name: &str) -> (String, Vec<String>) {
    match name {
        "filesystem" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-filesystem".to_string(),
                ".".to_string(),
            ],
        ),
        "github" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-github".to_string(),
            ],
        ),
        "postgres" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-postgres".to_string(),
            ],
        ),
        "sqlite" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-sqlite".to_string(),
            ],
        ),
        "brave-search" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-brave-search".to_string(),
            ],
        ),
        "google-maps" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-google-maps".to_string(),
            ],
        ),
        "slack" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-slack".to_string(),
            ],
        ),
        "memory" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-memory".to_string(),
            ],
        ),
        "fetch" => ("uvx".to_string(), vec!["mcp-server-fetch".to_string()]),
        "puppeteer" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-puppeteer".to_string(),
            ],
        ),
        "sequential-thinking" => (
            "npx".to_string(),
            vec![
                "-y".to_string(),
                "@modelcontextprotocol/server-sequential-thinking".to_string(),
            ],
        ),
        "time" => ("uvx".to_string(), vec!["mcp-server-time".to_string()]),
        _ => ("npx".to_string(), vec!["-y".to_string(), name.to_string()]),
    }
}
