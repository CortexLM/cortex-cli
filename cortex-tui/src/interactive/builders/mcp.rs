//! Builder for MCP server selection.

use crate::interactive::state::{InteractiveAction, InteractiveItem, InteractiveState};
use crate::modal::mcp_manager::{McpServerInfo, McpStatus};

/// Build an interactive state for MCP server management.
pub fn build_mcp_selector(servers: &[McpServerInfo]) -> InteractiveState {
    let mut items: Vec<InteractiveItem> = servers
        .iter()
        .map(|server| {
            let (icon, status_text) = match server.status {
                McpStatus::Running => ('🟢', "running"),
                McpStatus::Starting => ('🟡', "starting"),
                McpStatus::Stopped => ('⚫', "stopped"),
                McpStatus::Error => ('🔴', "error"),
            };
            
            let description = format!(
                "{} - {} tools",
                status_text,
                server.tool_count
            );
            
            let shortcut = server.name.chars().next().and_then(|c| {
                let c = c.to_ascii_lowercase();
                Some(c)
            });
            
            let mut item = InteractiveItem::new(&server.name, &server.name)
                .with_icon(icon)
                .with_description(description);
            
            if let Some(s) = shortcut {
                item = item.with_shortcut(s);
            }
            
            if server.requires_auth {
                item = item.with_metadata("requires_auth".to_string());
            }
            
            item
        })
        .collect();

    // Add "Add new server" option
    items.push(
        InteractiveItem::new("__add__", "+ Add MCP Server")
            .with_icon('➕')
            .with_description("Configure a new MCP server")
            .with_shortcut('+')
    );

    let title = if servers.is_empty() {
        "MCP Servers".to_string()
    } else {
        let running = servers.iter()
            .filter(|s| matches!(s.status, McpStatus::Running))
            .count();
        format!("MCP Servers ({}/{})", running, servers.len())
    };

    InteractiveState::new(title, items, InteractiveAction::McpServerAction)
}

/// Build an interactive state for MCP server actions (for a specific server).
pub fn build_mcp_server_actions(server: &McpServerInfo) -> InteractiveState {
    let mut items = Vec::new();
    
    match server.status {
        McpStatus::Running | McpStatus::Starting => {
            items.push(
                InteractiveItem::new("stop", "Stop Server")
                    .with_icon('⏹')
                    .with_shortcut('s')
            );
            items.push(
                InteractiveItem::new("restart", "Restart Server")
                    .with_icon('🔄')
                    .with_shortcut('r')
            );
        }
        McpStatus::Stopped | McpStatus::Error => {
            items.push(
                InteractiveItem::new("start", "Start Server")
                    .with_icon('▶')
                    .with_shortcut('s')
            );
        }
    }
    
    if server.requires_auth {
        items.push(
            InteractiveItem::new("auth", "Configure Authentication")
                .with_icon('🔑')
                .with_shortcut('a')
        );
    }
    
    items.push(
        InteractiveItem::new("logs", "View Logs")
            .with_icon('📋')
            .with_shortcut('l')
    );
    
    items.push(
        InteractiveItem::new("remove", "Remove Server")
            .with_icon('🗑')
            .with_shortcut('d')
            .with_description("Remove this server from configuration")
    );

    InteractiveState::new(
        format!("Actions: {}", server.name),
        items,
        InteractiveAction::Custom(format!("mcp:{}", server.name)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_server(name: &str, status: McpStatus) -> McpServerInfo {
        McpServerInfo {
            name: name.to_string(),
            status,
            tool_count: 5,
            error: None,
            requires_auth: false,
        }
    }

    #[test]
    fn test_build_mcp_selector_empty() {
        let state = build_mcp_selector(&[]);
        // Should have "Add new server" option
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].id, "__add__");
    }

    #[test]
    fn test_build_mcp_selector_with_servers() {
        let servers = vec![
            create_test_server("test1", McpStatus::Running),
            create_test_server("test2", McpStatus::Stopped),
        ];
        let state = build_mcp_selector(&servers);
        // 2 servers + 1 add option
        assert_eq!(state.items.len(), 3);
    }

    #[test]
    fn test_build_mcp_server_actions() {
        let server = create_test_server("test", McpStatus::Running);
        let state = build_mcp_server_actions(&server);
        // Stop, Restart, Logs, Remove
        assert!(state.items.len() >= 4);
    }
}
