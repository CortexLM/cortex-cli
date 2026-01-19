//! Providers card for selecting AI providers.
//!
//! This card displays available AI providers and allows the user to select one.

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Widget;

use crate::cards::{CancellationEvent, CardAction, CardResult, CardView};
use crate::widgets::{SelectionItem, SelectionList, SelectionResult};

// ============================================================
// PROVIDER INFO
// ============================================================

/// Information about a provider for display in the card.
#[derive(Debug, Clone)]
pub struct ProviderInfo {
    /// Provider identifier (e.g., "openrouter", "anthropic").
    pub id: String,
    /// Display name (e.g., "OpenRouter - Access multiple models").
    pub name: String,
    /// Optional description.
    pub description: Option<String>,
    /// Whether this is the currently active provider.
    pub is_current: bool,
    /// Whether the provider is configured (has API key, etc.).
    pub is_configured: bool,
}

impl ProviderInfo {
    /// Creates a new ProviderInfo.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: None,
            is_current: false,
            is_configured: false,
        }
    }

    /// Sets the description.
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Marks this provider as the current selection.
    pub fn with_current(mut self, is_current: bool) -> Self {
        self.is_current = is_current;
        self
    }

    /// Marks this provider as configured.
    pub fn with_configured(mut self, is_configured: bool) -> Self {
        self.is_configured = is_configured;
        self
    }
}

// ============================================================
// KNOWN PROVIDERS
// ============================================================

/// Returns the list of known providers with their default information.
pub fn known_providers() -> Vec<ProviderInfo> {
    vec![
        ProviderInfo::new("openrouter", "OpenRouter").with_description("Access multiple models"),
        ProviderInfo::new("anthropic", "Anthropic").with_description("Claude models"),
        ProviderInfo::new("openai", "OpenAI").with_description("GPT models"),
        ProviderInfo::new("ollama", "Ollama").with_description("Local models"),
        ProviderInfo::new("groq", "Groq").with_description("Fast inference"),
    ]
}

// ============================================================
// PROVIDERS CARD
// ============================================================

/// Card for selecting an AI provider.
pub struct ProvidersCard {
    /// Available providers.
    providers: Vec<ProviderInfo>,
    /// Selection list widget.
    list: SelectionList,
    /// Currently active provider ID.
    current_provider: Option<String>,
    /// Whether a selection has been made.
    completed: bool,
}

impl ProvidersCard {
    /// Creates a new ProvidersCard.
    pub fn new(providers: Vec<ProviderInfo>, current_provider: Option<String>) -> Self {
        // Convert ProviderInfo to SelectionItems
        let items: Vec<SelectionItem> = providers
            .iter()
            .map(|provider| {
                let is_current = current_provider
                    .as_ref()
                    .is_some_and(|current| current == &provider.id);

                // Build description with configuration status
                let mut desc_parts = Vec::new();
                if let Some(ref desc) = provider.description {
                    desc_parts.push(desc.clone());
                }
                if !provider.is_configured {
                    desc_parts.push("Not configured".to_string());
                }
                let description = desc_parts.join(" | ");

                let mut item = SelectionItem::new(&provider.name).with_current(is_current);
                if !description.is_empty() {
                    item = item.with_description(description);
                }
                item
            })
            .collect();

        // Small list, no search needed
        let list = SelectionList::new(items)
            .with_searchable(false)
            .with_max_visible(10);

        Self {
            providers,
            list,
            current_provider,
            completed: false,
        }
    }

    /// Creates a new ProvidersCard with known providers.
    pub fn with_known_providers(current_provider: Option<String>) -> Self {
        Self::new(known_providers(), current_provider)
    }

    /// Gets the currently selected provider info.
    pub fn selected_provider(&self) -> Option<&ProviderInfo> {
        self.list
            .selected_index()
            .and_then(|idx| self.providers.get(idx))
    }
}

impl CardView for ProvidersCard {
    fn title(&self) -> &str {
        "Providers"
    }

    fn desired_height(&self, max_height: u16, _width: u16) -> u16 {
        // Base height for list items + some padding
        let provider_count = self.providers.len() as u16;
        let content_height = provider_count + 1; // +1 for padding

        // Clamp between min 5 and max 10, respecting max_height
        content_height.clamp(5, 10).min(max_height)
    }

    fn render(&self, area: Rect, buf: &mut Buffer) {
        // Render the selection list
        (&self.list).render(area, buf);
    }

    fn handle_key(&mut self, key: KeyEvent) -> CardResult {
        match key.code {
            KeyCode::Esc => CardResult::Close,
            KeyCode::Enter => {
                // First let the list handle it to get the selection
                if let SelectionResult::Selected(idx) = self.list.handle_key(key) {
                    if let Some(provider) = self.providers.get(idx) {
                        self.completed = true;
                        return CardResult::Action(CardAction::SelectProvider(provider.id.clone()));
                    }
                }
                CardResult::Continue
            }
            _ => {
                // Let the list handle navigation
                match self.list.handle_key(key) {
                    SelectionResult::Selected(idx) => {
                        if let Some(provider) = self.providers.get(idx) {
                            self.completed = true;
                            CardResult::Action(CardAction::SelectProvider(provider.id.clone()))
                        } else {
                            CardResult::Continue
                        }
                    }
                    SelectionResult::Cancelled => CardResult::Close,
                    SelectionResult::None => CardResult::Continue,
                }
            }
        }
    }

    fn key_hints(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("\u{2191}\u{2193}", "navigate"),
            ("Enter", "select"),
            ("Esc", "close"),
        ]
    }

    fn on_cancel(&mut self) -> CancellationEvent {
        CancellationEvent::NotHandled
    }

    fn is_complete(&self) -> bool {
        self.completed
    }

    fn is_searchable(&self) -> bool {
        false
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn create_test_providers() -> Vec<ProviderInfo> {
        vec![
            ProviderInfo::new("openrouter", "OpenRouter")
                .with_description("Access multiple models")
                .with_configured(true)
                .with_current(false),
            ProviderInfo::new("anthropic", "Anthropic")
                .with_description("Claude models")
                .with_configured(true)
                .with_current(true),
            ProviderInfo::new("openai", "OpenAI")
                .with_description("GPT models")
                .with_configured(false)
                .with_current(false),
        ]
    }

    #[test]
    fn test_new_card() {
        let providers = create_test_providers();
        let card = ProvidersCard::new(providers, Some("anthropic".to_string()));

        assert_eq!(card.title(), "Providers");
        assert!(!card.is_complete());
        assert!(!card.is_searchable());
    }

    #[test]
    fn test_with_known_providers() {
        let card = ProvidersCard::with_known_providers(Some("openrouter".to_string()));

        assert_eq!(card.title(), "Providers");
        assert_eq!(card.providers.len(), 5);
    }

    #[test]
    fn test_known_providers() {
        let providers = known_providers();

        assert_eq!(providers.len(), 5);
        assert!(providers.iter().any(|p| p.id == "openrouter"));
        assert!(providers.iter().any(|p| p.id == "anthropic"));
        assert!(providers.iter().any(|p| p.id == "openai"));
        assert!(providers.iter().any(|p| p.id == "ollama"));
        assert!(providers.iter().any(|p| p.id == "groq"));
    }

    #[test]
    fn test_desired_height() {
        let providers = create_test_providers();
        let card = ProvidersCard::new(providers, None);

        // With 3 providers + 1 padding = 4, clamped to min 5
        let height = card.desired_height(20, 80);
        assert!(height >= 5);
        assert!(height <= 10);
    }

    #[test]
    fn test_key_hints() {
        let providers = create_test_providers();
        let card = ProvidersCard::new(providers, None);

        let hints = card.key_hints();
        assert_eq!(hints.len(), 3);
        assert!(hints.iter().any(|(k, _)| *k == "Enter"));
        assert!(hints.iter().any(|(k, _)| *k == "Esc"));
        assert!(
            hints
                .iter()
                .any(|(k, v)| *k == "\u{2191}\u{2193}" && *v == "navigate")
        );
    }

    #[test]
    fn test_escape_closes() {
        let providers = create_test_providers();
        let mut card = ProvidersCard::new(providers, None);

        let key = KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE);
        let result = card.handle_key(key);

        assert!(matches!(result, CardResult::Close));
    }

    #[test]
    fn test_enter_selects() {
        let providers = create_test_providers();
        let mut card = ProvidersCard::new(providers, Some("anthropic".to_string()));

        let key = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let result = card.handle_key(key);

        // Should select the current provider (anthropic) since cursor starts at current item
        if let CardResult::Action(CardAction::SelectProvider(id)) = result {
            assert_eq!(id, "anthropic");
        } else {
            panic!("Expected SelectProvider action");
        }
    }

    #[test]
    fn test_navigation() {
        let providers = create_test_providers();
        let mut card = ProvidersCard::new(providers, None);

        // Move down
        let down = KeyEvent::new(KeyCode::Down, KeyModifiers::NONE);
        card.handle_key(down);

        // Select (should be anthropic now, index 1)
        let enter = KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE);
        let result = card.handle_key(enter);

        if let CardResult::Action(CardAction::SelectProvider(id)) = result {
            assert_eq!(id, "anthropic");
        } else {
            panic!("Expected SelectProvider action");
        }
    }

    #[test]
    fn test_provider_info_builder() {
        let provider = ProviderInfo::new("test", "Test Provider")
            .with_description("A test provider")
            .with_current(true)
            .with_configured(true);

        assert_eq!(provider.id, "test");
        assert_eq!(provider.name, "Test Provider");
        assert_eq!(provider.description, Some("A test provider".to_string()));
        assert!(provider.is_current);
        assert!(provider.is_configured);
    }

    #[test]
    fn test_selected_provider() {
        let providers = create_test_providers();
        let card = ProvidersCard::new(providers, None);

        // Should have first provider selected by default
        let selected = card.selected_provider();
        assert!(selected.is_some());
        assert_eq!(selected.unwrap().id, "openrouter");
    }

    #[test]
    fn test_on_cancel() {
        let providers = create_test_providers();
        let mut card = ProvidersCard::new(providers, None);

        let result = card.on_cancel();
        assert!(matches!(result, CancellationEvent::NotHandled));
    }
}
