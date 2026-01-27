//! Prompt macros storage for reusable text snippets.
//!
//! This module provides functionality for saving, loading, and managing
//! named prompt macros that users can quickly reuse.
//!
//! (#3085 Prompt Macros for Reusable Text)

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use crate::providers::config::CortexConfig;

// ============================================================
// TYPES
// ============================================================

/// A saved prompt macro.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptMacro {
    /// The macro name (identifier).
    pub name: String,
    /// The macro content (text to insert).
    pub content: String,
    /// When the macro was created.
    pub created_at: i64,
    /// When the macro was last used.
    #[serde(default)]
    pub last_used_at: Option<i64>,
    /// Number of times the macro has been used.
    #[serde(default)]
    pub use_count: u32,
}

impl PromptMacro {
    /// Creates a new prompt macro.
    pub fn new(name: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            content: content.into(),
            created_at: chrono::Utc::now().timestamp(),
            last_used_at: None,
            use_count: 0,
        }
    }

    /// Records a usage of this macro.
    pub fn record_use(&mut self) {
        self.last_used_at = Some(chrono::Utc::now().timestamp());
        self.use_count += 1;
    }
}

/// Collection of prompt macros.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MacroStore {
    /// Macros indexed by name.
    pub macros: HashMap<String, PromptMacro>,
}

// ============================================================
// MACRO STORAGE
// ============================================================

/// Manages prompt macro storage on disk.
pub struct MacroStorage {
    /// Path to the macros file.
    path: PathBuf,
    /// In-memory cache of macros.
    store: MacroStore,
}

impl MacroStorage {
    /// Creates a new macro storage.
    pub fn new() -> Result<Self> {
        let config_dir = CortexConfig::config_dir()?;
        let path = config_dir.join("macros.json");
        let store = Self::load_from_path(&path).unwrap_or_default();

        Ok(Self { path, store })
    }

    /// Creates a macro storage with a custom path.
    pub fn with_path(path: PathBuf) -> Self {
        let store = Self::load_from_path(&path).unwrap_or_default();
        Self { path, store }
    }

    /// Loads macros from a file path.
    fn load_from_path(path: &PathBuf) -> Result<MacroStore> {
        if path.exists() {
            let content = fs::read_to_string(path)
                .with_context(|| format!("Failed to read macros file: {:?}", path))?;
            let store: MacroStore = serde_json::from_str(&content)
                .with_context(|| format!("Failed to parse macros file: {:?}", path))?;
            Ok(store)
        } else {
            Ok(MacroStore::default())
        }
    }

    /// Saves macros to disk.
    fn save(&self) -> Result<()> {
        // Ensure parent directory exists
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }

        let content =
            serde_json::to_string_pretty(&self.store).context("Failed to serialize macros")?;
        fs::write(&self.path, content)
            .with_context(|| format!("Failed to write macros file: {:?}", self.path))?;

        Ok(())
    }

    /// Gets a macro by name.
    pub fn get(&self, name: &str) -> Option<&PromptMacro> {
        self.store.macros.get(name)
    }

    /// Gets a macro by name and records its usage.
    pub fn use_macro(&mut self, name: &str) -> Option<String> {
        if let Some(m) = self.store.macros.get_mut(name) {
            m.record_use();
            let content = m.content.clone();
            let _ = self.save(); // Best effort save
            Some(content)
        } else {
            None
        }
    }

    /// Saves a new macro.
    pub fn save_macro(
        &mut self,
        name: impl Into<String>,
        content: impl Into<String>,
    ) -> Result<()> {
        let name = name.into();
        let m = PromptMacro::new(&name, content);
        self.store.macros.insert(name, m);
        self.save()
    }

    /// Deletes a macro.
    pub fn delete(&mut self, name: &str) -> Result<bool> {
        let removed = self.store.macros.remove(name).is_some();
        if removed {
            self.save()?;
        }
        Ok(removed)
    }

    /// Lists all macros.
    pub fn list(&self) -> Vec<&PromptMacro> {
        let mut macros: Vec<_> = self.store.macros.values().collect();
        // Sort by use count (most used first), then by name
        macros.sort_by(|a, b| {
            b.use_count
                .cmp(&a.use_count)
                .then_with(|| a.name.cmp(&b.name))
        });
        macros
    }

    /// Returns the number of saved macros.
    pub fn len(&self) -> usize {
        self.store.macros.len()
    }

    /// Returns true if no macros are saved.
    pub fn is_empty(&self) -> bool {
        self.store.macros.is_empty()
    }

    /// Formats macros list for display.
    pub fn format_list(&self) -> String {
        if self.is_empty() {
            return "No macros saved.\n\nUse '/macro save <name> <content>' to create one."
                .to_string();
        }

        let mut output = String::from("Saved Macros:\n\n");
        for m in self.list() {
            let preview = if m.content.len() > 50 {
                format!("{}...", &m.content[..47])
            } else {
                m.content.clone()
            };
            output.push_str(&format!(
                "  {} - \"{}\" (used {} times)\n",
                m.name,
                preview.replace('\n', "\\n"),
                m.use_count
            ));
        }
        output.push_str("\nUse '/macro <name>' to insert a macro.");
        output
    }
}

impl Default for MacroStorage {
    fn default() -> Self {
        Self::new().expect("Failed to create macro storage")
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_storage() -> (MacroStorage, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("macros.json");
        let storage = MacroStorage::with_path(path);
        (storage, temp_dir)
    }

    #[test]
    fn test_save_and_get_macro() {
        let (mut storage, _temp) = create_test_storage();

        storage.save_macro("test", "Hello, world!").unwrap();

        let m = storage.get("test").unwrap();
        assert_eq!(m.name, "test");
        assert_eq!(m.content, "Hello, world!");
        assert_eq!(m.use_count, 0);
    }

    #[test]
    fn test_use_macro() {
        let (mut storage, _temp) = create_test_storage();

        storage.save_macro("greeting", "Hello!").unwrap();

        let content = storage.use_macro("greeting").unwrap();
        assert_eq!(content, "Hello!");

        let m = storage.get("greeting").unwrap();
        assert_eq!(m.use_count, 1);
        assert!(m.last_used_at.is_some());
    }

    #[test]
    fn test_delete_macro() {
        let (mut storage, _temp) = create_test_storage();

        storage.save_macro("temp", "Temporary").unwrap();
        assert!(storage.get("temp").is_some());

        let deleted = storage.delete("temp").unwrap();
        assert!(deleted);
        assert!(storage.get("temp").is_none());
    }

    #[test]
    fn test_list_macros() {
        let (mut storage, _temp) = create_test_storage();

        storage.save_macro("a", "Content A").unwrap();
        storage.save_macro("b", "Content B").unwrap();
        storage.save_macro("c", "Content C").unwrap();

        let list = storage.list();
        assert_eq!(list.len(), 3);
    }

    #[test]
    fn test_persistence() {
        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("macros.json");

        // Create and save
        {
            let mut storage = MacroStorage::with_path(path.clone());
            storage.save_macro("persist", "Persistent content").unwrap();
        }

        // Load and verify
        {
            let storage = MacroStorage::with_path(path);
            let m = storage.get("persist").unwrap();
            assert_eq!(m.content, "Persistent content");
        }
    }

    #[test]
    fn test_format_list() {
        let (mut storage, _temp) = create_test_storage();

        storage.save_macro("short", "Hi").unwrap();
        storage
            .save_macro(
                "long",
                "This is a very long macro content that should be truncated in the preview",
            )
            .unwrap();

        let formatted = storage.format_list();
        assert!(formatted.contains("short"));
        assert!(formatted.contains("long"));
        assert!(formatted.contains("..."));
    }
}
