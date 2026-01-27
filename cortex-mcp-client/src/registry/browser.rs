//! MCP Registry Browser
//!
//! Interactive browser for discovering and selecting MCP servers from the registry.

use super::data::{McpCategory, McpRegistry, McpServerEntry};
use std::fmt;

// ============================================================================
// Browser State
// ============================================================================

/// Interactive browser state for navigating the MCP registry.
#[derive(Debug, Clone)]
pub struct McpRegistryBrowser {
    /// The underlying registry data.
    registry: McpRegistry,
    /// Current search query (if any).
    search_query: Option<String>,
    /// Current category filter (if any).
    category_filter: Option<McpCategory>,
    /// Currently selected server index.
    selected_index: usize,
    /// Cached filtered results.
    filtered_results: Vec<usize>,
}

impl McpRegistryBrowser {
    /// Create a new browser with the embedded registry.
    pub fn new() -> Self {
        let registry = McpRegistry::load();
        let filtered_results: Vec<usize> = (0..registry.servers.len()).collect();

        Self {
            registry,
            search_query: None,
            category_filter: None,
            selected_index: 0,
            filtered_results,
        }
    }

    /// Create a browser from a custom registry.
    pub fn with_registry(registry: McpRegistry) -> Self {
        let filtered_results: Vec<usize> = (0..registry.servers.len()).collect();

        Self {
            registry,
            search_query: None,
            category_filter: None,
            selected_index: 0,
            filtered_results,
        }
    }

    /// Set the search query and update filtered results.
    pub fn set_search(&mut self, query: impl Into<String>) {
        let query = query.into();
        self.search_query = if query.is_empty() { None } else { Some(query) };
        self.update_filtered_results();
        self.selected_index = 0;
    }

    /// Clear the search query.
    pub fn clear_search(&mut self) {
        self.search_query = None;
        self.update_filtered_results();
        self.selected_index = 0;
    }

    /// Set the category filter.
    pub fn set_category(&mut self, category: Option<McpCategory>) {
        self.category_filter = category;
        self.update_filtered_results();
        self.selected_index = 0;
    }

    /// Cycle to the next category.
    pub fn next_category(&mut self) {
        let categories = McpCategory::all();
        match self.category_filter {
            None => {
                self.category_filter = Some(categories[0]);
            }
            Some(current) => {
                let idx = categories.iter().position(|&c| c == current).unwrap_or(0);
                if idx + 1 >= categories.len() {
                    self.category_filter = None;
                } else {
                    self.category_filter = Some(categories[idx + 1]);
                }
            }
        }
        self.update_filtered_results();
        self.selected_index = 0;
    }

    /// Cycle to the previous category.
    pub fn prev_category(&mut self) {
        let categories = McpCategory::all();
        match self.category_filter {
            None => {
                self.category_filter = Some(categories[categories.len() - 1]);
            }
            Some(current) => {
                let idx = categories.iter().position(|&c| c == current).unwrap_or(0);
                if idx == 0 {
                    self.category_filter = None;
                } else {
                    self.category_filter = Some(categories[idx - 1]);
                }
            }
        }
        self.update_filtered_results();
        self.selected_index = 0;
    }

    /// Update the filtered results based on current search and category.
    fn update_filtered_results(&mut self) {
        self.filtered_results = self
            .registry
            .servers
            .iter()
            .enumerate()
            .filter(|(_, server)| {
                // Category filter
                let category_match = self.category_filter.map_or(true, |c| server.category == c);

                // Search filter
                let search_match = self.search_query.as_ref().map_or(true, |q| {
                    let q = q.to_lowercase();
                    server.name.to_lowercase().contains(&q)
                        || server.description.to_lowercase().contains(&q)
                        || server.id.to_lowercase().contains(&q)
                        || server.tags.iter().any(|t| t.to_lowercase().contains(&q))
                });

                category_match && search_match
            })
            .map(|(idx, _)| idx)
            .collect();
    }

    /// Move selection up.
    pub fn select_up(&mut self) {
        if !self.filtered_results.is_empty() && self.selected_index > 0 {
            self.selected_index -= 1;
        }
    }

    /// Move selection down.
    pub fn select_down(&mut self) {
        if !self.filtered_results.is_empty()
            && self.selected_index < self.filtered_results.len() - 1
        {
            self.selected_index += 1;
        }
    }

    /// Move selection to the beginning.
    pub fn select_first(&mut self) {
        self.selected_index = 0;
    }

    /// Move selection to the end.
    pub fn select_last(&mut self) {
        if !self.filtered_results.is_empty() {
            self.selected_index = self.filtered_results.len() - 1;
        }
    }

    /// Get the currently selected server.
    pub fn selected(&self) -> Option<&McpServerEntry> {
        self.filtered_results
            .get(self.selected_index)
            .and_then(|&idx| self.registry.servers.get(idx))
    }

    /// Get the currently selected server's ID.
    pub fn selected_id(&self) -> Option<&str> {
        self.selected().map(|s| s.id.as_str())
    }

    /// Get the current selection index.
    pub fn selected_index(&self) -> usize {
        self.selected_index
    }

    /// Get the filtered server list.
    pub fn filtered(&self) -> Vec<&McpServerEntry> {
        self.filtered_results
            .iter()
            .filter_map(|&idx| self.registry.servers.get(idx))
            .collect()
    }

    /// Get the count of filtered results.
    pub fn filtered_count(&self) -> usize {
        self.filtered_results.len()
    }

    /// Get the total count of servers in the registry.
    pub fn total_count(&self) -> usize {
        self.registry.servers.len()
    }

    /// Get the current search query.
    pub fn search_query(&self) -> Option<&str> {
        self.search_query.as_deref()
    }

    /// Get the current category filter.
    pub fn category_filter(&self) -> Option<McpCategory> {
        self.category_filter
    }

    /// Get a server by ID.
    pub fn get(&self, id: &str) -> Option<&McpServerEntry> {
        self.registry.get(id)
    }

    /// Get the underlying registry.
    pub fn registry(&self) -> &McpRegistry {
        &self.registry
    }

    /// Get categories with their counts (based on current filters).
    pub fn category_counts(&self) -> Vec<(McpCategory, usize)> {
        let mut counts = std::collections::HashMap::new();

        for &idx in &self.filtered_results {
            if let Some(server) = self.registry.servers.get(idx) {
                *counts.entry(server.category).or_insert(0) += 1;
            }
        }

        let mut result: Vec<_> = counts.into_iter().collect();
        result.sort_by_key(|(cat, _)| *cat as u8);
        result
    }

    /// Format the current filter status for display.
    pub fn filter_status(&self) -> String {
        let mut parts = Vec::new();

        if let Some(ref query) = self.search_query {
            parts.push(format!("Search: \"{}\"", query));
        }

        if let Some(category) = self.category_filter {
            parts.push(format!("Category: {}", category.display_name()));
        }

        if parts.is_empty() {
            format!("Showing all {} servers", self.total_count())
        } else {
            format!(
                "{} ({}/{} servers)",
                parts.join(" | "),
                self.filtered_count(),
                self.total_count()
            )
        }
    }
}

impl Default for McpRegistryBrowser {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Display Helpers
// ============================================================================

/// Browser view item for display.
#[derive(Debug, Clone)]
pub struct BrowserViewItem<'a> {
    /// The server entry.
    pub server: &'a McpServerEntry,
    /// Whether this item is selected.
    pub selected: bool,
    /// Index in the filtered list.
    pub index: usize,
}

impl<'a> BrowserViewItem<'a> {
    /// Format for list display.
    pub fn list_line(&self) -> String {
        let env_indicator = if self.server.requires_env() {
            " [!]"
        } else {
            ""
        };

        format!(
            "{} {} - {}{}",
            self.server.category.icon(),
            self.server.name,
            truncate(&self.server.description, 50),
            env_indicator
        )
    }

    /// Format detailed view.
    pub fn detail_view(&self) -> String {
        let mut lines = Vec::new();

        lines.push(format!(
            "{} {}",
            self.server.category.icon(),
            self.server.name
        ));
        lines.push(format!("ID: {}", self.server.id));
        lines.push(format!("Category: {}", self.server.category.display_name()));
        lines.push(String::new());
        lines.push(self.server.description.clone());
        lines.push(String::new());
        lines.push(format!("Install: {}", self.server.install_command()));

        if !self.server.required_env.is_empty() {
            lines.push(String::new());
            lines.push("Required environment variables:".to_string());
            for env in &self.server.required_env {
                lines.push(format!("  - {}", env));
            }
        }

        if let Some(ref homepage) = self.server.homepage {
            lines.push(String::new());
            lines.push(format!("Homepage: {}", homepage));
        }

        if !self.server.tags.is_empty() {
            lines.push(String::new());
            lines.push(format!("Tags: {}", self.server.tags.join(", ")));
        }

        lines.join("\n")
    }
}

/// Iterator over browser view items.
pub struct BrowserViewIterator<'a> {
    browser: &'a McpRegistryBrowser,
    current: usize,
}

impl<'a> Iterator for BrowserViewIterator<'a> {
    type Item = BrowserViewItem<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current >= self.browser.filtered_results.len() {
            return None;
        }

        let idx = self.browser.filtered_results[self.current];
        let server = self.browser.registry.servers.get(idx)?;
        let selected = self.current == self.browser.selected_index;
        let item = BrowserViewItem {
            server,
            selected,
            index: self.current,
        };

        self.current += 1;
        Some(item)
    }
}

impl McpRegistryBrowser {
    /// Get an iterator over view items.
    pub fn view_items(&self) -> BrowserViewIterator<'_> {
        BrowserViewIterator {
            browser: self,
            current: 0,
        }
    }

    /// Get view items for a specific page.
    pub fn view_page(&self, page: usize, items_per_page: usize) -> Vec<BrowserViewItem<'_>> {
        let start = page * items_per_page;
        let end = (start + items_per_page).min(self.filtered_results.len());

        (start..end)
            .filter_map(|i| {
                let idx = self.filtered_results.get(i)?;
                let server = self.registry.servers.get(*idx)?;
                let selected = i == self.selected_index;
                Some(BrowserViewItem {
                    server,
                    selected,
                    index: i,
                })
            })
            .collect()
    }

    /// Get the current page number.
    pub fn current_page(&self, items_per_page: usize) -> usize {
        if items_per_page == 0 {
            return 0;
        }
        self.selected_index / items_per_page
    }

    /// Get the total number of pages.
    pub fn total_pages(&self, items_per_page: usize) -> usize {
        if items_per_page == 0 {
            return 1;
        }
        (self.filtered_results.len() + items_per_page - 1) / items_per_page
    }
}

// ============================================================================
// CLI Output Formatting
// ============================================================================

/// Format for CLI table output.
pub struct CliTableFormatter<'a> {
    browser: &'a McpRegistryBrowser,
}

impl<'a> CliTableFormatter<'a> {
    /// Create a new table formatter.
    pub fn new(browser: &'a McpRegistryBrowser) -> Self {
        Self { browser }
    }

    /// Format as a simple table.
    pub fn format_simple(&self) -> String {
        let mut lines = Vec::new();

        // Header
        lines.push(format!(
            "{:<15} {:<20} {:<12} {}",
            "ID", "NAME", "CATEGORY", "DESCRIPTION"
        ));
        lines.push("-".repeat(80));

        // Rows
        for item in self.browser.view_items() {
            lines.push(format!(
                "{:<15} {:<20} {:<12} {}",
                truncate(&item.server.id, 15),
                truncate(&item.server.name, 20),
                truncate(item.server.category.display_name(), 12),
                truncate(&item.server.description, 40)
            ));
        }

        // Footer
        lines.push("-".repeat(80));
        lines.push(self.browser.filter_status());

        lines.join("\n")
    }

    /// Format as detailed list.
    pub fn format_detailed(&self) -> String {
        let mut lines = Vec::new();

        for item in self.browser.view_items() {
            lines.push(item.detail_view());
            lines.push(String::new());
            lines.push("─".repeat(60));
            lines.push(String::new());
        }

        if lines.is_empty() {
            lines.push("No servers found matching the current filters.".to_string());
        }

        lines.join("\n")
    }

    /// Format as JSON.
    pub fn format_json(&self) -> Result<String, serde_json::Error> {
        let servers: Vec<_> = self.browser.filtered().into_iter().collect();
        serde_json::to_string_pretty(&servers)
    }
}

impl fmt::Display for CliTableFormatter<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.format_simple())
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Truncate a string to a maximum length.
fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else if max_len <= 3 {
        ".".repeat(max_len)
    } else {
        format!("{}...", &s[..max_len - 3])
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_browser_new() {
        let browser = McpRegistryBrowser::new();
        assert!(browser.total_count() > 0);
        assert_eq!(browser.filtered_count(), browser.total_count());
    }

    #[test]
    fn test_browser_search() {
        let mut browser = McpRegistryBrowser::new();
        browser.set_search("database");
        assert!(browser.filtered_count() > 0);
        assert!(browser.filtered_count() < browser.total_count());

        // All results should contain "database" in name or description
        for server in browser.filtered() {
            let matches = server.name.to_lowercase().contains("database")
                || server.description.to_lowercase().contains("database")
                || server
                    .tags
                    .iter()
                    .any(|t| t.to_lowercase().contains("database"));
            assert!(matches, "Server {} should match 'database'", server.id);
        }
    }

    #[test]
    fn test_browser_category_filter() {
        let mut browser = McpRegistryBrowser::new();
        browser.set_category(Some(McpCategory::Database));

        assert!(browser.filtered_count() > 0);
        for server in browser.filtered() {
            assert_eq!(server.category, McpCategory::Database);
        }
    }

    #[test]
    fn test_browser_navigation() {
        let mut browser = McpRegistryBrowser::new();

        // Initial state
        assert_eq!(browser.selected_index(), 0);

        // Move down
        browser.select_down();
        assert_eq!(browser.selected_index(), 1);

        // Move up
        browser.select_up();
        assert_eq!(browser.selected_index(), 0);

        // Can't go above 0
        browser.select_up();
        assert_eq!(browser.selected_index(), 0);

        // Select last
        browser.select_last();
        assert_eq!(browser.selected_index(), browser.filtered_count() - 1);

        // Select first
        browser.select_first();
        assert_eq!(browser.selected_index(), 0);
    }

    #[test]
    fn test_browser_category_cycling() {
        let mut browser = McpRegistryBrowser::new();

        assert!(browser.category_filter().is_none());

        browser.next_category();
        assert!(browser.category_filter().is_some());

        // Cycle through all categories
        for _ in 0..McpCategory::all().len() {
            browser.next_category();
        }
        // Should be back to None
        assert!(browser.category_filter().is_none());
    }

    #[test]
    fn test_browser_combined_filters() {
        let mut browser = McpRegistryBrowser::new();
        browser.set_category(Some(McpCategory::Database));
        browser.set_search("postgres");

        for server in browser.filtered() {
            assert_eq!(server.category, McpCategory::Database);
            let matches = server.name.to_lowercase().contains("postgres")
                || server.description.to_lowercase().contains("postgres")
                || server.id.to_lowercase().contains("postgres")
                || server
                    .tags
                    .iter()
                    .any(|t| t.to_lowercase().contains("postgres"));
            assert!(matches, "Server {} should match 'postgres'", server.id);
        }
    }

    #[test]
    fn test_browser_view_items() {
        let browser = McpRegistryBrowser::new();
        let items: Vec<_> = browser.view_items().collect();

        assert_eq!(items.len(), browser.filtered_count());
        assert!(items.iter().filter(|i| i.selected).count() == 1);
    }

    #[test]
    fn test_truncate() {
        assert_eq!(truncate("hello", 10), "hello");
        assert_eq!(truncate("hello world", 8), "hello...");
        assert_eq!(truncate("hi", 2), "hi");
        assert_eq!(truncate("hello", 3), "...");
    }

    #[test]
    fn test_cli_formatter() {
        let browser = McpRegistryBrowser::new();
        let formatter = CliTableFormatter::new(&browser);

        let output = formatter.format_simple();
        assert!(output.contains("ID"));
        assert!(output.contains("NAME"));
        assert!(output.contains("CATEGORY"));

        let json = formatter.format_json().unwrap();
        assert!(json.starts_with('['));
        assert!(json.ends_with(']'));
    }
}
