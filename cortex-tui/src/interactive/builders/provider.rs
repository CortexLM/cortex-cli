//! Builder for provider selection.

use crate::interactive::state::{InteractiveAction, InteractiveItem, InteractiveState};
use crate::providers::config::PROVIDERS;

/// Build an interactive state for provider selection.
pub fn build_provider_selector(current_provider: Option<&str>) -> InteractiveState {
    let mut items = Vec::new();

    for provider in PROVIDERS {
        let has_key = if provider.requires_key {
            std::env::var(provider.env_var).is_ok()
        } else {
            true
        };

        let is_current = current_provider.map(|c| c == provider.id).unwrap_or(false);

        let description = if !has_key {
            format!("needs {}", provider.env_var)
        } else if is_current {
            "active".to_string()
        } else {
            "configured".to_string()
        };

        let shortcut = provider.name.chars().next().and_then(|c| {
            let c = c.to_ascii_lowercase();
            // Avoid conflicts
            if items
                .iter()
                .any(|i: &InteractiveItem| i.shortcut == Some(c))
            {
                None
            } else {
                Some(c)
            }
        });

        let item = InteractiveItem::new(provider.id, provider.name)
            .with_description(description)
            .with_disabled(!has_key)
            .with_current(is_current)
            .with_icon(if has_key { '✓' } else { '○' });

        let item = if let Some(s) = shortcut {
            item.with_shortcut(s)
        } else {
            item
        };

        items.push(item);
    }

    // Sort: current first, then configured, then unconfigured
    items.sort_by(|a, b| {
        if a.is_current && !b.is_current {
            std::cmp::Ordering::Less
        } else if !a.is_current && b.is_current {
            std::cmp::Ordering::Greater
        } else if !a.disabled && b.disabled {
            std::cmp::Ordering::Less
        } else if a.disabled && !b.disabled {
            std::cmp::Ordering::Greater
        } else {
            a.label.cmp(&b.label)
        }
    });

    InteractiveState::new("Select Provider", items, InteractiveAction::SetProvider)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_provider_selector() {
        let state = build_provider_selector(None);
        assert!(!state.items.is_empty());
        assert_eq!(state.title, "Select Provider");
    }
}
