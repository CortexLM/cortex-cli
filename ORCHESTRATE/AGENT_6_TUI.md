# AGENT_6: TUI Backtracking & UX Improvements

## Mission

Implémenter le système de backtracking TUI (navigation dans l'historique de conversation avec undo) et améliorer l'UX générale, inspiré d'OpenAI Codex et OpenCode.

## Contexte

**Source de référence:** AMELIORATIONS.md Sections 9, 4.2, 16.4.5, 21.1.5  
**Priorité:** 🟠 Important  
**Effort estimé:** 4-5 jours développeur  
**Dépendances internes:** cortex-tui/, cortex-core/, cortex-ghost/

## État Actuel dans cortex-cli

- `cortex-tui/` - TUI fonctionnel avec Ratatui
- `cortex-ghost/` - Système de undo basique
- `cortex-core/` - Widgets et animations
- ❌ Backtracking via Esc
- ❌ Navigation dans le transcript
- ❌ Fork de session depuis un point
- ❌ @ mentions pour fichiers
- ❌ Prompt editor externe (Ctrl+G)

## Objectifs Spécifiques

### 1. Système de Backtracking

Créer `cortex-tui/src/backtrack.rs`:

```rust
//! TUI Backtracking System
//! 
//! Permet de naviguer dans l'historique de conversation et de revenir
//! à des états précédents via double-Esc.

use std::time::{Duration, Instant};

/// État du système de backtracking
pub struct BacktrackState {
    /// Mode actif ou non
    mode: BacktrackMode,
    /// Index du message sélectionné (0 = dernier)
    selected_index: usize,
    /// Timestamp du dernier Esc
    last_esc: Option<Instant>,
    /// Historique des messages
    messages: Vec<MessageSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BacktrackMode {
    /// Mode normal - pas de backtracking
    Normal,
    /// Mode "primed" - un Esc pressé, en attente du second
    Primed,
    /// Mode overlay - navigation active
    Overlay,
}

#[derive(Debug, Clone)]
pub struct MessageSnapshot {
    pub id: String,
    pub role: MessageRole,
    pub content: String,
    pub timestamp: DateTime<Utc>,
    pub tool_calls: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

impl BacktrackState {
    pub fn new() -> Self {
        Self {
            mode: BacktrackMode::Normal,
            selected_index: 0,
            last_esc: None,
            messages: Vec::new(),
        }
    }
    
    /// Met à jour l'historique avec les nouveaux messages
    pub fn update_messages(&mut self, messages: Vec<MessageSnapshot>) {
        self.messages = messages;
        // Reset selection si on dépasse
        if self.selected_index >= self.messages.len() {
            self.selected_index = 0;
        }
    }
    
    /// Gère la pression de la touche Esc
    pub fn handle_esc(&mut self) -> BacktrackAction {
        let now = Instant::now();
        
        match self.mode {
            BacktrackMode::Normal => {
                // Premier Esc - passer en mode primed
                self.mode = BacktrackMode::Primed;
                self.last_esc = Some(now);
                BacktrackAction::ShowHint("Press Esc again to rewind")
            }
            BacktrackMode::Primed => {
                // Vérifier si dans la fenêtre de temps (500ms)
                if let Some(last) = self.last_esc {
                    if now.duration_since(last) < Duration::from_millis(500) {
                        // Deuxième Esc rapide - ouvrir l'overlay
                        self.mode = BacktrackMode::Overlay;
                        return BacktrackAction::OpenOverlay;
                    }
                }
                // Trop lent - reset
                self.mode = BacktrackMode::Normal;
                self.last_esc = None;
                BacktrackAction::None
            }
            BacktrackMode::Overlay => {
                // Esc dans l'overlay - remonter d'un message
                self.navigate(-1);
                BacktrackAction::UpdateSelection(self.selected_index)
            }
        }
    }
    
    /// Gère les touches directionnelles
    pub fn handle_arrow(&mut self, direction: Direction) -> BacktrackAction {
        if self.mode != BacktrackMode::Overlay {
            return BacktrackAction::None;
        }
        
        match direction {
            Direction::Left | Direction::Up => self.navigate(-1),
            Direction::Right | Direction::Down => self.navigate(1),
        }
        
        BacktrackAction::UpdateSelection(self.selected_index)
    }
    
    /// Gère Enter - confirmer le rollback
    pub fn handle_enter(&mut self) -> BacktrackAction {
        if self.mode != BacktrackMode::Overlay {
            return BacktrackAction::None;
        }
        
        let selected = self.messages.get(self.selected_index).cloned();
        self.close();
        
        match selected {
            Some(msg) => BacktrackAction::RollbackTo(msg.id),
            None => BacktrackAction::None,
        }
    }
    
    /// Ferme l'overlay sans action
    pub fn close(&mut self) {
        self.mode = BacktrackMode::Normal;
        self.selected_index = 0;
        self.last_esc = None;
    }
    
    fn navigate(&mut self, delta: i32) {
        let new_index = (self.selected_index as i32 + delta)
            .max(0)
            .min(self.messages.len().saturating_sub(1) as i32);
        self.selected_index = new_index as usize;
    }
    
    pub fn is_overlay_open(&self) -> bool {
        self.mode == BacktrackMode::Overlay
    }
    
    pub fn selected_message(&self) -> Option<&MessageSnapshot> {
        self.messages.get(self.selected_index)
    }
    
    pub fn messages(&self) -> &[MessageSnapshot] {
        &self.messages
    }
}

pub enum BacktrackAction {
    None,
    ShowHint(&'static str),
    OpenOverlay,
    UpdateSelection(usize),
    RollbackTo(String),
}

pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}
```

### 2. Widget Overlay de Backtracking

Créer `cortex-core/src/widgets/backtrack_overlay.rs`:

```rust
use ratatui::{
    prelude::*,
    widgets::{Block, Borders, Clear, List, ListItem, ListState, Paragraph},
};

pub struct BacktrackOverlay<'a> {
    messages: &'a [MessageSnapshot],
    selected: usize,
    style: CortexStyle,
}

impl<'a> BacktrackOverlay<'a> {
    pub fn new(messages: &'a [MessageSnapshot], selected: usize) -> Self {
        Self {
            messages,
            selected,
            style: CortexStyle::default(),
        }
    }
}

impl<'a> Widget for BacktrackOverlay<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Fond semi-transparent
        Clear.render(area, buf);
        
        // Calculer la zone de l'overlay (80% de la largeur, 60% de la hauteur)
        let overlay_area = centered_rect(80, 60, area);
        
        // Bloc principal
        let block = Block::default()
            .title(" Rewind Session (←/→ navigate, Enter confirm, Esc cancel) ")
            .borders(Borders::ALL)
            .border_style(Style::default().fg(self.style.purple()));
        
        let inner = block.inner(overlay_area);
        block.render(overlay_area, buf);
        
        // Liste des messages
        let items: Vec<ListItem> = self.messages
            .iter()
            .enumerate()
            .map(|(i, msg)| {
                let prefix = match msg.role {
                    MessageRole::User => "👤",
                    MessageRole::Assistant => "🤖",
                    MessageRole::System => "⚙️",
                };
                
                let content = truncate(&msg.content, inner.width as usize - 10);
                let time = msg.timestamp.format("%H:%M:%S").to_string();
                
                let style = if i == self.selected {
                    Style::default().bg(self.style.surface_1()).bold()
                } else {
                    Style::default()
                };
                
                ListItem::new(format!("{} {} [{}]", prefix, content, time))
                    .style(style)
            })
            .collect();
        
        let mut state = ListState::default();
        state.select(Some(self.selected));
        
        let list = List::new(items)
            .highlight_style(Style::default().bg(self.style.surface_2()))
            .highlight_symbol("▶ ");
        
        StatefulWidget::render(list, inner, buf, &mut state);
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::vertical([
        Constraint::Percentage((100 - percent_y) / 2),
        Constraint::Percentage(percent_y),
        Constraint::Percentage((100 - percent_y) / 2),
    ])
    .split(r);

    Layout::horizontal([
        Constraint::Percentage((100 - percent_x) / 2),
        Constraint::Percentage(percent_x),
        Constraint::Percentage((100 - percent_x) / 2),
    ])
    .split(popup_layout[1])[1]
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len - 3])
    }
}
```

### 3. Fork Session depuis Backtrack

Étendre `cortex-tui/src/backtrack.rs`:

```rust
impl BacktrackState {
    /// Fork la session à partir du message sélectionné
    pub fn fork_from_selected(&self) -> Option<ForkRequest> {
        self.selected_message().map(|msg| ForkRequest {
            message_id: msg.id.clone(),
            timestamp: msg.timestamp,
            new_session_id: Uuid::new_v4().to_string(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ForkRequest {
    pub message_id: String,
    pub timestamp: DateTime<Utc>,
    pub new_session_id: String,
}
```

### 4. @ Mentions pour Fichiers

Créer `cortex-tui/src/mentions.rs`:

```rust
//! Système de @ mentions pour référencer rapidement des fichiers

use std::path::PathBuf;

pub struct FileMentionState {
    /// Popup active ou non
    active: bool,
    /// Texte de recherche
    query: String,
    /// Résultats de la recherche
    results: Vec<PathBuf>,
    /// Index sélectionné
    selected: usize,
    /// Position du curseur où insérer
    cursor_pos: usize,
}

impl FileMentionState {
    pub fn new() -> Self {
        Self {
            active: false,
            query: String::new(),
            results: Vec::new(),
            selected: 0,
            cursor_pos: 0,
        }
    }
    
    /// Détecte si on doit activer le popup
    pub fn check_trigger(&mut self, input: &str, cursor: usize) -> bool {
        // Trouver le @ le plus proche avant le curseur
        let before_cursor = &input[..cursor];
        if let Some(at_pos) = before_cursor.rfind('@') {
            // Vérifier qu'il n'y a pas d'espace entre @ et le curseur
            let after_at = &before_cursor[at_pos + 1..];
            if !after_at.contains(' ') {
                self.active = true;
                self.query = after_at.to_string();
                self.cursor_pos = at_pos;
                return true;
            }
        }
        self.active = false;
        false
    }
    
    /// Met à jour les résultats de recherche
    pub async fn search(&mut self, workspace: &Path) -> Result<(), std::io::Error> {
        if self.query.is_empty() {
            self.results.clear();
            return Ok(());
        }
        
        self.results = fuzzy_search_files(workspace, &self.query, 10).await?;
        self.selected = 0;
        Ok(())
    }
    
    /// Sélectionne le fichier suivant/précédent
    pub fn navigate(&mut self, delta: i32) {
        if self.results.is_empty() {
            return;
        }
        let new = (self.selected as i32 + delta)
            .rem_euclid(self.results.len() as i32);
        self.selected = new as usize;
    }
    
    /// Confirme la sélection et retourne le texte à insérer
    pub fn confirm(&mut self) -> Option<MentionInsert> {
        let path = self.results.get(self.selected)?.clone();
        let result = MentionInsert {
            start: self.cursor_pos,
            end: self.cursor_pos + self.query.len() + 1, // +1 pour @
            text: path.display().to_string(),
        };
        self.close();
        Some(result)
    }
    
    pub fn close(&mut self) {
        self.active = false;
        self.query.clear();
        self.results.clear();
        self.selected = 0;
    }
    
    pub fn is_active(&self) -> bool {
        self.active
    }
}

#[derive(Debug)]
pub struct MentionInsert {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// Recherche fuzzy dans les fichiers du workspace
async fn fuzzy_search_files(
    workspace: &Path,
    query: &str,
    limit: usize,
) -> Result<Vec<PathBuf>, std::io::Error> {
    use fuzzy_matcher::FuzzyMatcher;
    use fuzzy_matcher::skim::SkimMatcherV2;
    
    let matcher = SkimMatcherV2::default();
    let mut scored: Vec<(i64, PathBuf)> = Vec::new();
    
    // Walk the directory (ignore hidden, node_modules, target, etc.)
    for entry in walkdir::WalkDir::new(workspace)
        .into_iter()
        .filter_entry(|e| !is_hidden(e))
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .take(1000) // Limite pour la performance
    {
        let path = entry.path().strip_prefix(workspace).unwrap_or(entry.path());
        let path_str = path.to_string_lossy();
        
        if let Some(score) = matcher.fuzzy_match(&path_str, query) {
            scored.push((score, path.to_path_buf()));
        }
    }
    
    // Trier par score décroissant
    scored.sort_by(|a, b| b.0.cmp(&a.0));
    
    Ok(scored.into_iter().take(limit).map(|(_, p)| p).collect())
}

fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry.file_name()
        .to_str()
        .map(|s| s.starts_with('.') || 
             s == "node_modules" || 
             s == "target" ||
             s == "__pycache__")
        .unwrap_or(false)
}
```

### 5. Widget de Mentions

```rust
// cortex-core/src/widgets/mention_popup.rs

pub struct MentionPopup<'a> {
    results: &'a [PathBuf],
    selected: usize,
    query: &'a str,
    style: CortexStyle,
}

impl<'a> Widget for MentionPopup<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if self.results.is_empty() {
            return;
        }
        
        // Calculer la position (juste au-dessus du curseur)
        let height = (self.results.len() + 2).min(12) as u16;
        let width = 50;
        
        let popup_area = Rect::new(
            area.x,
            area.y.saturating_sub(height),
            width.min(area.width),
            height,
        );
        
        Clear.render(popup_area, buf);
        
        let block = Block::default()
            .title(format!(" @{} ", self.query))
            .borders(Borders::ALL)
            .border_style(Style::default().fg(self.style.border()));
        
        let inner = block.inner(popup_area);
        block.render(popup_area, buf);
        
        let items: Vec<ListItem> = self.results
            .iter()
            .enumerate()
            .map(|(i, path)| {
                let style = if i == self.selected {
                    Style::default().bg(self.style.surface_1()).bold()
                } else {
                    Style::default()
                };
                ListItem::new(path.display().to_string()).style(style)
            })
            .collect();
        
        let list = List::new(items);
        Widget::render(list, inner, buf);
    }
}
```

### 6. External Prompt Editor (Ctrl+G)

Ajouter dans `cortex-tui/src/input.rs`:

```rust
/// Ouvre l'éditeur externe pour composer un prompt long
pub async fn open_external_editor(initial_content: &str) -> Result<String, EditorError> {
    use std::process::Command;
    use tempfile::NamedTempFile;
    
    // Créer un fichier temporaire avec le contenu initial
    let mut temp_file = NamedTempFile::new()?;
    temp_file.write_all(initial_content.as_bytes())?;
    let temp_path = temp_file.path().to_owned();
    
    // Déterminer l'éditeur
    let editor = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vim".to_string());
    
    // Lancer l'éditeur
    let status = Command::new(&editor)
        .arg(&temp_path)
        .status()?;
    
    if !status.success() {
        return Err(EditorError::EditorFailed(status));
    }
    
    // Lire le contenu modifié
    let content = std::fs::read_to_string(&temp_path)?;
    
    Ok(content.trim().to_string())
}

#[derive(Debug, thiserror::Error)]
pub enum EditorError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Editor exited with status: {0}")]
    EditorFailed(std::process::ExitStatus),
}
```

## Fichiers à Créer

```
cortex-tui/src/
├── backtrack.rs
├── mentions.rs
├── input.rs  # Si n'existe pas

cortex-core/src/widgets/
├── backtrack_overlay.rs
├── mention_popup.rs
```

## Fichiers à Modifier

1. `cortex-tui/src/app.rs` - Intégrer BacktrackState et FileMentionState
2. `cortex-tui/src/actions.rs` - Ajouter actions Backtrack/Mention
3. `cortex-core/src/widgets/mod.rs` - Exports
4. `cortex-tui/Cargo.toml` - Ajouter fuzzy-matcher, walkdir

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_backtrack_double_esc() {
        let mut state = BacktrackState::new();
        
        // Premier Esc - primed
        let action = state.handle_esc();
        assert!(matches!(action, BacktrackAction::ShowHint(_)));
        assert_eq!(state.mode, BacktrackMode::Primed);
        
        // Deuxième Esc rapide - overlay
        std::thread::sleep(Duration::from_millis(100));
        let action = state.handle_esc();
        assert!(matches!(action, BacktrackAction::OpenOverlay));
        assert_eq!(state.mode, BacktrackMode::Overlay);
    }
    
    #[test]
    fn test_backtrack_timeout() {
        let mut state = BacktrackState::new();
        
        state.handle_esc(); // Prime
        std::thread::sleep(Duration::from_millis(600)); // Attendre
        let action = state.handle_esc();
        
        // Timeout - revient à normal
        assert!(matches!(action, BacktrackAction::None));
        assert_eq!(state.mode, BacktrackMode::Normal);
    }
    
    #[test]
    fn test_mention_trigger() {
        let mut state = FileMentionState::new();
        
        // @ déclenche le popup
        assert!(state.check_trigger("Hello @src", 10));
        assert!(state.active);
        assert_eq!(state.query, "src");
        
        // Pas de @ = pas de popup
        state.close();
        assert!(!state.check_trigger("Hello world", 5));
    }
    
    #[tokio::test]
    async fn test_fuzzy_search() {
        let workspace = PathBuf::from(".");
        let results = fuzzy_search_files(&workspace, "lib", 5).await.unwrap();
        // Devrait trouver lib.rs, etc.
        assert!(!results.is_empty());
    }
}
```

## Sécurité

1. **Limiter la recherche** - Max 1000 fichiers scannés
2. **Ignorer les dossiers sensibles** - .git, node_modules, target
3. **Valider les chemins** - Pas de path traversal via mentions
4. **Temp files cleanup** - Nettoyer les fichiers temporaires de l'éditeur

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Scanner tout le filesystem sans limite
2. ❌ Laisser des fichiers temporaires traîner
3. ❌ Permettre d'insérer des chemins absolus arbitraires
4. ❌ Bloquer l'UI pendant la recherche fuzzy
5. ❌ Ignorer les erreurs de l'éditeur externe

## Critères de Succès

- [ ] Double-Esc ouvre l'overlay de backtracking
- [ ] Navigation ←/→ dans le transcript
- [ ] Enter confirme le rollback
- [ ] Fork session fonctionne
- [ ] @ déclenche le popup de fichiers
- [ ] Recherche fuzzy performante
- [ ] Ctrl+G ouvre l'éditeur externe
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Backtrack state machine | 1 jour |
| Backtrack overlay widget | 0.5 jour |
| Fork session | 0.5 jour |
| @ Mentions | 1 jour |
| Mention popup widget | 0.5 jour |
| External editor | 0.5 jour |
| Tests et intégration | 1 jour |
| **Total** | **5 jours** |

---

*Agent autonome - Pas de dépendance externe*
