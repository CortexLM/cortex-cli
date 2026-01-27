# AGENT_6: Auto-Compaction Intelligent

## Mission

Améliorer le système de compaction automatique du contexte avec déclenchement à seuil configurable et "completion buffer" pour le raisonnement.

## Contexte

**Priorité:** 🟠 Important  
**Effort estimé:** 2-3 jours développeur  
**Présent dans:** Claude Code, Droid

## État Actuel dans cortex-cli

### Ce qui existe déjà ✅

- `cortex-compact/src/compactor.rs` - Compaction de base
- `cortex-compact/src/summarizer.rs` - Summarization
- `cortex-compact/src/config.rs` - Configuration

### Ce qui manque ❌

- Déclenchement automatique à 64-75%
- "Completion buffer" pour raisonnement
- Métriques de compression
- Commande `/compact [prompt]` améliorée

## Objectifs Spécifiques

### 1. Auto-Trigger System

```rust
// cortex-compact/src/auto_trigger.rs

pub struct AutoCompactTrigger {
    config: CompactConfig,
    context_size_watcher: ContextSizeWatcher,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CompactConfig {
    /// Seuil de déclenchement (0.0-1.0)
    pub trigger_threshold: f64,  // Default: 0.65
    /// Buffer réservé pour la complétion
    pub completion_buffer: f64,  // Default: 0.25
    /// Taille cible après compaction
    pub target_size: f64,        // Default: 0.50
    /// Activer l'auto-compaction
    pub auto_enabled: bool,      // Default: true
}

impl Default for CompactConfig {
    fn default() -> Self {
        Self {
            trigger_threshold: 0.65,
            completion_buffer: 0.25,
            target_size: 0.50,
            auto_enabled: true,
        }
    }
}

impl AutoCompactTrigger {
    /// Vérifie si la compaction doit être déclenchée
    pub fn should_compact(&self, current_usage: f64) -> bool {
        self.config.auto_enabled && current_usage >= self.config.trigger_threshold
    }
    
    /// Calcule la taille cible en tokens
    pub fn target_tokens(&self, max_tokens: usize) -> usize {
        (max_tokens as f64 * self.config.target_size) as usize
    }
    
    /// Tokens disponibles pour la complétion
    pub fn completion_tokens(&self, max_tokens: usize) -> usize {
        (max_tokens as f64 * self.config.completion_buffer) as usize
    }
}
```

### 2. Context Size Watcher

```rust
// cortex-compact/src/watcher.rs

use tokio::sync::watch;

pub struct ContextSizeWatcher {
    tx: watch::Sender<ContextMetrics>,
    rx: watch::Receiver<ContextMetrics>,
}

#[derive(Clone, Debug)]
pub struct ContextMetrics {
    pub current_tokens: usize,
    pub max_tokens: usize,
    pub usage_ratio: f64,
    pub message_count: usize,
}

impl ContextSizeWatcher {
    pub fn new(max_tokens: usize) -> Self {
        let (tx, rx) = watch::channel(ContextMetrics {
            current_tokens: 0,
            max_tokens,
            usage_ratio: 0.0,
            message_count: 0,
        });
        Self { tx, rx }
    }
    
    /// Met à jour les métriques
    pub fn update(&self, tokens: usize, messages: usize) {
        let metrics = ContextMetrics {
            current_tokens: tokens,
            max_tokens: self.rx.borrow().max_tokens,
            usage_ratio: tokens as f64 / self.rx.borrow().max_tokens as f64,
            message_count: messages,
        };
        let _ = self.tx.send(metrics);
    }
    
    /// S'abonne aux changements
    pub fn subscribe(&self) -> watch::Receiver<ContextMetrics> {
        self.rx.clone()
    }
    
    /// Métriques actuelles
    pub fn current(&self) -> ContextMetrics {
        self.rx.borrow().clone()
    }
}
```

### 3. Smart Compactor

```rust
// cortex-compact/src/smart.rs

pub struct SmartCompactor {
    summarizer: Summarizer,
    config: CompactConfig,
}

impl SmartCompactor {
    /// Compacte intelligemment le contexte
    pub async fn compact(
        &self,
        messages: Vec<Message>,
        custom_prompt: Option<&str>,
    ) -> Result<CompactResult> {
        let before_tokens = count_tokens(&messages);
        
        // Identifier les messages à préserver (récents, importants)
        let (preserve, compactable) = self.partition_messages(&messages);
        
        // Générer le résumé
        let summary_prompt = custom_prompt.unwrap_or(DEFAULT_SUMMARY_PROMPT);
        let summary = self.summarizer
            .summarize(&compactable, summary_prompt)
            .await?;
        
        // Reconstruire le contexte
        let mut new_messages = vec![
            Message::system(format!(
                "## Previous Context Summary\n\n{}\n\n---",
                summary
            )),
        ];
        new_messages.extend(preserve);
        
        let after_tokens = count_tokens(&new_messages);
        
        Ok(CompactResult {
            messages: new_messages,
            before_tokens,
            after_tokens,
            compression_ratio: 1.0 - (after_tokens as f64 / before_tokens as f64),
            summary,
        })
    }
    
    /// Partitionne les messages en préservés/compactables
    fn partition_messages(&self, messages: &[Message]) -> (Vec<Message>, Vec<Message>) {
        let preserve_count = (messages.len() as f64 * 0.2).ceil() as usize;
        let preserve_count = preserve_count.max(3); // Au moins 3 messages récents
        
        let split_point = messages.len().saturating_sub(preserve_count);
        
        (
            messages[split_point..].to_vec(),
            messages[..split_point].to_vec(),
        )
    }
}

#[derive(Debug)]
pub struct CompactResult {
    pub messages: Vec<Message>,
    pub before_tokens: usize,
    pub after_tokens: usize,
    pub compression_ratio: f64,
    pub summary: String,
}
```

### 4. TUI Integration

```rust
// cortex-tui/src/commands/executor.rs

// Ajouter dans le handler de commandes
"compact" => {
    let custom_prompt = cmd.args.first().map(|s| s.as_str());
    
    CommandResult::Async(format!(
        "compact:{}",
        custom_prompt.unwrap_or("")
    ))
}

// Dans le handler async
async fn handle_compact(session: &mut Session, custom_prompt: Option<&str>) -> Result<()> {
    let compactor = SmartCompactor::new(session.config.compact.clone());
    
    let result = compactor.compact(
        session.messages.clone(),
        custom_prompt,
    ).await?;
    
    session.messages = result.messages;
    
    session.add_system_message(format!(
        "✅ Context compacted: {} → {} tokens ({:.0}% reduction)",
        result.before_tokens,
        result.after_tokens,
        result.compression_ratio * 100.0,
    ));
    
    Ok(())
}
```

### 5. Metrics Display

```rust
// cortex-tui/src/widgets/context_bar.rs

pub struct ContextBar {
    metrics: ContextMetrics,
    config: CompactConfig,
}

impl Widget for ContextBar {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let ratio = self.metrics.usage_ratio;
        
        // Couleur selon le niveau
        let color = if ratio >= self.config.trigger_threshold {
            Color::Red
        } else if ratio >= self.config.trigger_threshold * 0.8 {
            Color::Yellow
        } else {
            Color::Green
        };
        
        // Barre de progression
        let gauge = Gauge::default()
            .block(Block::default().title("Context"))
            .gauge_style(Style::default().fg(color))
            .ratio(ratio)
            .label(format!(
                "{}/{} tokens ({:.0}%)",
                self.metrics.current_tokens,
                self.metrics.max_tokens,
                ratio * 100.0,
            ));
            
        gauge.render(area, buf);
    }
}
```

## Fichiers à Modifier

1. `cortex-compact/src/lib.rs` - Exports
2. `cortex-compact/src/config.rs` - Étendre config
3. `cortex-tui/src/commands/executor.rs` - Handler /compact
4. `cortex-tui/src/widgets/mod.rs` - Context bar

## Fichiers à Créer

```
cortex-compact/src/
├── auto_trigger.rs
├── watcher.rs
└── smart.rs

cortex-tui/src/widgets/
└── context_bar.rs
```

## Tests

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_should_compact() {
        let config = CompactConfig::default();
        let trigger = AutoCompactTrigger::new(config);
        
        assert!(!trigger.should_compact(0.5));
        assert!(trigger.should_compact(0.7));
    }
    
    #[test]
    fn test_target_tokens() {
        let config = CompactConfig::default();
        let trigger = AutoCompactTrigger::new(config);
        
        let target = trigger.target_tokens(100_000);
        assert_eq!(target, 50_000);
    }
    
    #[tokio::test]
    async fn test_smart_compact() {
        let compactor = SmartCompactor::new(CompactConfig::default());
        let messages = generate_test_messages(50);
        
        let result = compactor.compact(messages, None).await.unwrap();
        
        assert!(result.after_tokens < result.before_tokens);
        assert!(result.compression_ratio > 0.0);
    }
}
```

## Critères de Succès

- [ ] Auto-compaction à 65% par défaut
- [ ] Buffer de complétion réservé
- [ ] `/compact [prompt]` fonctionne
- [ ] Barre de contexte dans le TUI
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Auto-trigger system | 0.5 jour |
| Smart compactor | 1 jour |
| TUI integration | 0.5 jour |
| Tests et documentation | 0.5 jour |
| **Total** | **2.5 jours** |

---

*Agent autonome - Pas de dépendance externe*
