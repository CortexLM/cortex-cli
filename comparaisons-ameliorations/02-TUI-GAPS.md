# TUI: Fonctionnalites Manquantes

## Fonctionnalites Critiques Absentes

### 1. Skill Mentions (`$skill_name`) ❌
**Codex**: `chatwidget/skills.rs` avec `find_skill_mentions()`
- Parse `$skill_name` dans l'input utilisateur
- Popup de selection `skill_popup.rs`
- Injection automatique dans le contexte

**Implementation requise**:
```rust
// cortex-tui/src/skills/mentions.rs
pub fn find_skill_mentions(text: &str, skills: &[SkillMetadata]) -> Vec<SkillMention> {
    let re = Regex::new(r"\$([a-zA-Z0-9_-]+)").unwrap();
    re.captures_iter(text)
        .filter_map(|cap| {
            let name = &cap[1];
            skills.iter().find(|s| s.name == name)
                .map(|s| SkillMention { name: name.to_string(), skill: s.clone() })
        })
        .collect()
}
```

### 2. File Search (`@filename`) ❌
**Codex**: `file_search.rs` + `file_search_popup.rs`
- Recherche debounced asynchrone
- Fuzzy matching avec `codex_file_search`
- Popup avec resultats en temps reel

**Implementation requise**:
- Creer `cortex-tui/src/widgets/file_search_popup.rs`
- Integrer avec `AutocompleteTrigger::Mention`
- Utiliser `cortex-file-search` existant

### 3. Backtrack System (Esc-Esc-Enter) ❌
**Codex**: `app_backtrack.rs` (800+ lignes)
- Esc prime le mode backtrack
- Second Esc ouvre transcript overlay
- Fleches navigent les messages utilisateur
- Enter confirme le rollback
- `ThreadRollback` protocol avec core

**Implementation requise**:
```rust
// cortex-tui/src/backtrack.rs
pub struct BacktrackState {
    primed: bool,
    selected_turn: Option<usize>,
    transcript_visible: bool,
}

impl BacktrackState {
    pub fn handle_esc(&mut self) -> BacktrackAction {
        if !self.primed {
            self.primed = true;
            BacktrackAction::Prime
        } else {
            self.transcript_visible = true;
            BacktrackAction::ShowTranscript
        }
    }
}
```

### 4. Streaming Markdown ❌
**Codex**: 
- `markdown_render.rs` - Parser avec styles
- `markdown_stream.rs` - `MarkdownStreamCollector`
- Commits sur newline pour animation fluide

**Cortex actuel**: `Typewriter` animation caractere par caractere sans parsing markdown

**Implementation requise**:
- Porter `markdown_render.rs` (pulldown-cmark)
- Creer `MarkdownStreamCollector`
- Remplacer `Typewriter` par streaming markdown-aware

## Fonctionnalites Presentes dans les Deux

| Composant | Cortex | Codex |
|-----------|--------|-------|
| Status Indicator | ✅ | ✅ |
| Toast/Notifications | ✅ | ✅ |
| Approval Overlay | ✅ | ✅ |
| Selection List | ✅ | ✅ |
| Command Palette | ✅ | ✅ |
| Model Picker | ✅ | ✅ |
| Key Hints/Footer | ✅ | ✅ |
| Text Input | ✅ | ✅ |
| Session Management | ✅ | ✅ |

## Avantages Uniques de Cortex (A Conserver)

| Feature | Description |
|---------|-------------|
| **Provider Picker** | Selection multi-provider (OpenRouter, Anthropic, etc.) |
| **Form Modal System** | Builder de formulaires generique |
| **Interactive Input Mode** | Wizards multi-etapes structures |
| **Subagent Task Display** | Tracking visuel des sous-agents |
| **MCP Server Manager** | UI pour gerer les serveurs MCP |
| **Text Selection** | Copy/paste dans le chat |
| **Permission Mode Cycling** | High/Medium/Low/Yolo |
| **120 FPS Rendering** | Animation fluide |

## Tableau de Priorite

| Fonctionnalite | Priorite | Effort | Impact UX |
|---------------|----------|--------|-----------|
| Skill Mentions ($) | **Critique** | Moyen | Eleve |
| File Search (@) | **Critique** | Moyen | Eleve |
| Backtrack (Undo) | **Haute** | Moyen | Eleve |
| Streaming Markdown | **Haute** | Moyen | Moyen |
| Slash Commands (harmoniser) | Basse | Faible | Faible |
