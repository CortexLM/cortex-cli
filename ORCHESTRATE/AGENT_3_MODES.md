# AGENT_3: Plan Mode & Spec Mode

## Mission

Implémenter les modes Plan et Specification qui permettent à l'agent de suggérer des changements sans les appliquer, inspiré de Droid, OpenCode et Claude Code.

## Contexte

**Source de référence:** AMELIORATIONS.md Sections 3.1, 4.3, 16.3.5  
**Priorité:** 🔴 Critique  
**Effort estimé:** 4-5 jours développeur  
**Dépendances internes:** cortex-tui/, cortex-engine/, cortex-agents/

## État Actuel dans cortex-cli

- `cortex-agents/` a `AgentMode` enum avec Build/Plan mais implémentation limitée
- Pas de mode Spec complet
- Pas de toggle Tab dans le TUI
- Pas d'indicateur visuel du mode

## Objectifs Spécifiques

### 1. Étendre AgentMode

Modifier `cortex-agents/src/agent.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AgentMode {
    /// Mode build - accès complet, peut modifier les fichiers
    #[default]
    Build,
    /// Mode plan - read-only, suggère des changements
    Plan,
    /// Mode spec - génère un plan détaillé avant implémentation
    Spec,
}

impl AgentMode {
    pub fn can_write(&self) -> bool {
        matches!(self, AgentMode::Build)
    }
    
    pub fn can_execute(&self) -> bool {
        matches!(self, AgentMode::Build)
    }
    
    pub fn needs_approval_before_build(&self) -> bool {
        matches!(self, AgentMode::Spec)
    }
    
    pub fn display_name(&self) -> &'static str {
        match self {
            AgentMode::Build => "Build",
            AgentMode::Plan => "Plan",
            AgentMode::Spec => "Spec",
        }
    }
    
    pub fn indicator(&self) -> &'static str {
        match self {
            AgentMode::Build => "🔨",
            AgentMode::Plan => "📋",
            AgentMode::Spec => "📝",
        }
    }
    
    /// Cycle au mode suivant (Tab toggle)
    pub fn next(&self) -> Self {
        match self {
            AgentMode::Build => AgentMode::Plan,
            AgentMode::Plan => AgentMode::Spec,
            AgentMode::Spec => AgentMode::Build,
        }
    }
}
```

### 2. Système Spec Mode

Créer `cortex-agents/src/spec/`:

```rust
// spec/mod.rs
pub mod plan;
pub mod approval;
pub mod transition;

// spec/plan.rs
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecPlan {
    pub title: String,
    pub summary: String,
    pub steps: Vec<SpecStep>,
    pub files_affected: Vec<PathBuf>,
    pub estimated_changes: usize,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecStep {
    pub id: usize,
    pub description: String,
    pub file_changes: Vec<FileChange>,
    pub dependencies: Vec<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileChange {
    pub path: PathBuf,
    pub change_type: ChangeType,
    pub description: String,
    pub diff_preview: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ChangeType {
    Create,
    Modify,
    Delete,
    Rename { from: PathBuf },
}

impl SpecPlan {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            summary: String::new(),
            steps: Vec::new(),
            files_affected: Vec::new(),
            estimated_changes: 0,
            created_at: Utc::now(),
        }
    }
    
    pub fn add_step(&mut self, step: SpecStep) {
        self.estimated_changes += step.file_changes.len();
        for change in &step.file_changes {
            if !self.files_affected.contains(&change.path) {
                self.files_affected.push(change.path.clone());
            }
        }
        self.steps.push(step);
    }
    
    /// Génère le markdown pour affichage
    pub fn to_markdown(&self) -> String {
        let mut md = format!("# {}\n\n", self.title);
        md.push_str(&format!("{}\n\n", self.summary));
        md.push_str("## Steps\n\n");
        for (i, step) in self.steps.iter().enumerate() {
            md.push_str(&format!("{}. {}\n", i + 1, step.description));
            for change in &step.file_changes {
                md.push_str(&format!("   - {} `{}`\n", 
                    change.change_type.verb(), 
                    change.path.display()
                ));
            }
        }
        md.push_str(&format!("\n**Files affected:** {}\n", self.files_affected.len()));
        md
    }
}

impl ChangeType {
    pub fn verb(&self) -> &'static str {
        match self {
            ChangeType::Create => "Create",
            ChangeType::Modify => "Modify",
            ChangeType::Delete => "Delete",
            ChangeType::Rename { .. } => "Rename",
        }
    }
}
```

### 3. Approval System

```rust
// spec/approval.rs
use tokio::sync::oneshot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalDecision {
    Approved,
    ApprovedWithChanges(Vec<String>),
    Rejected(String),
    Deferred,
}

pub struct ApprovalRequest {
    pub plan: SpecPlan,
    pub response_tx: oneshot::Sender<ApprovalDecision>,
}

pub struct ApprovalManager {
    pending: Option<ApprovalRequest>,
}

impl ApprovalManager {
    pub fn new() -> Self {
        Self { pending: None }
    }
    
    /// Demande l'approbation d'un plan
    pub async fn request_approval(&mut self, plan: SpecPlan) -> ApprovalDecision {
        let (tx, rx) = oneshot::channel();
        self.pending = Some(ApprovalRequest { plan, response_tx: tx });
        rx.await.unwrap_or(ApprovalDecision::Rejected("Timeout".into()))
    }
    
    /// Récupère la demande en attente pour le TUI
    pub fn get_pending(&self) -> Option<&SpecPlan> {
        self.pending.as_ref().map(|r| &r.plan)
    }
    
    /// Répond à la demande d'approbation
    pub fn respond(&mut self, decision: ApprovalDecision) {
        if let Some(request) = self.pending.take() {
            let _ = request.response_tx.send(decision);
        }
    }
}
```

### 4. Mode Transition

```rust
// spec/transition.rs

pub struct ModeTransition {
    from: AgentMode,
    to: AgentMode,
    plan: Option<SpecPlan>,
}

impl ModeTransition {
    pub fn toggle(current: AgentMode) -> Self {
        Self {
            from: current,
            to: current.next(),
            plan: None,
        }
    }
    
    pub fn to_build_from_spec(plan: SpecPlan) -> Self {
        Self {
            from: AgentMode::Spec,
            to: AgentMode::Build,
            plan: Some(plan),
        }
    }
    
    /// Applique la transition et retourne les instructions système modifiées
    pub fn apply(&self, base_prompt: &str) -> String {
        match self.to {
            AgentMode::Build => base_prompt.to_string(),
            AgentMode::Plan => format!(
                "{}\n\n## Mode: Plan (Read-Only)\n\
                You are in PLAN MODE. You CANNOT modify files.\n\
                Instead, describe HOW you would implement the changes.\n\
                - Explain your approach step by step\n\
                - List the files you would modify\n\
                - Show code snippets as examples\n\
                - DO NOT use Edit, Create, or Execute tools\n",
                base_prompt
            ),
            AgentMode::Spec => format!(
                "{}\n\n## Mode: Specification\n\
                You are in SPEC MODE. Generate a detailed plan BEFORE implementing.\n\
                - Create a structured plan with numbered steps\n\
                - List all files that will be affected\n\
                - Describe each change in detail\n\
                - Wait for user approval before proceeding\n\
                - Use the SpecPlan tool to submit your plan\n",
                base_prompt
            ),
        }
    }
}
```

### 5. TUI Mode Toggle

Modifier `cortex-tui/src/actions.rs`:

```rust
// Ajouter dans l'enum Action
pub enum Action {
    // ... existing actions ...
    ToggleMode,  // Tab key
    ApproveSpec,
    RejectSpec,
}

// Ajouter dans le key mapper
impl DefaultKeyMapper {
    pub fn map_key(&self, key: KeyEvent) -> Action {
        match key.code {
            // ... existing mappings ...
            KeyCode::Tab if !self.is_input_mode() => Action::ToggleMode,
            KeyCode::Enter if self.has_pending_spec() => Action::ApproveSpec,
            KeyCode::Esc if self.has_pending_spec() => Action::RejectSpec,
            // ...
        }
    }
}
```

### 6. Mode Indicator Widget

Créer `cortex-core/src/widgets/mode_indicator.rs`:

```rust
use ratatui::{
    prelude::*,
    widgets::{Block, Paragraph, Widget},
};
use crate::style::CortexStyle;

pub struct ModeIndicator {
    mode: AgentMode,
    style: CortexStyle,
}

impl ModeIndicator {
    pub fn new(mode: AgentMode) -> Self {
        Self {
            mode,
            style: CortexStyle::default(),
        }
    }
}

impl Widget for ModeIndicator {
    fn render(self, area: Rect, buf: &mut Buffer) {
        let (text, color) = match self.mode {
            AgentMode::Build => ("🔨 BUILD", self.style.green()),
            AgentMode::Plan => ("📋 PLAN", self.style.yellow()),
            AgentMode::Spec => ("📝 SPEC", self.style.purple()),
        };
        
        let paragraph = Paragraph::new(text)
            .style(Style::default().fg(color).bold())
            .alignment(Alignment::Right);
            
        paragraph.render(area, buf);
    }
}
```

### 7. Tool Filtering par Mode

Modifier `cortex-agents/src/permission.rs`:

```rust
impl PermissionConfig {
    /// Filtre les outils disponibles selon le mode
    pub fn filter_tools_for_mode(&self, mode: AgentMode) -> Self {
        match mode {
            AgentMode::Build => self.clone(),
            AgentMode::Plan | AgentMode::Spec => {
                Self {
                    file_edit: Permission::Denied,
                    file_create: Permission::Denied,
                    bash_execute: Permission::Denied,
                    // Garder les outils de lecture
                    file_read: self.file_read,
                    web_search: self.web_search,
                    ..self.clone()
                }
            }
        }
    }
}
```

## Fichiers à Créer

```
cortex-agents/src/
├── spec/
│   ├── mod.rs
│   ├── plan.rs
│   ├── approval.rs
│   └── transition.rs

cortex-core/src/widgets/
└── mode_indicator.rs
```

## Fichiers à Modifier

1. `cortex-agents/src/agent.rs` - Étendre AgentMode
2. `cortex-agents/src/permission.rs` - Filtrage par mode
3. `cortex-agents/src/lib.rs` - Exports
4. `cortex-tui/src/actions.rs` - Actions Toggle
5. `cortex-tui/src/app.rs` - Gestion du mode
6. `cortex-core/src/widgets/mod.rs` - Export indicator

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_mode_toggle_cycle() {
        let mode = AgentMode::Build;
        assert_eq!(mode.next(), AgentMode::Plan);
        assert_eq!(mode.next().next(), AgentMode::Spec);
        assert_eq!(mode.next().next().next(), AgentMode::Build);
    }
    
    #[test]
    fn test_mode_permissions() {
        assert!(AgentMode::Build.can_write());
        assert!(!AgentMode::Plan.can_write());
        assert!(!AgentMode::Spec.can_write());
    }
    
    #[test]
    fn test_spec_plan_markdown() {
        let mut plan = SpecPlan::new("Add feature");
        plan.summary = "Adding new feature X".into();
        plan.add_step(SpecStep {
            id: 1,
            description: "Create component".into(),
            file_changes: vec![FileChange {
                path: "src/component.rs".into(),
                change_type: ChangeType::Create,
                description: "New component".into(),
                diff_preview: None,
            }],
            dependencies: vec![],
        });
        
        let md = plan.to_markdown();
        assert!(md.contains("# Add feature"));
        assert!(md.contains("Create `src/component.rs`"));
    }
    
    #[test]
    fn test_tool_filtering_plan_mode() {
        let config = PermissionConfig::full_access();
        let filtered = config.filter_tools_for_mode(AgentMode::Plan);
        
        assert_eq!(filtered.file_edit, Permission::Denied);
        assert_eq!(filtered.file_create, Permission::Denied);
        assert!(filtered.file_read.is_allowed());
    }
    
    #[tokio::test]
    async fn test_approval_flow() {
        let mut manager = ApprovalManager::new();
        let plan = SpecPlan::new("Test Plan");
        
        // Spawn approval request
        let handle = tokio::spawn(async move {
            manager.request_approval(plan).await
        });
        
        // Simulate user approval
        tokio::time::sleep(Duration::from_millis(10)).await;
        // manager.respond(ApprovalDecision::Approved);
        
        // ...
    }
}
```

## Intégration TUI

### Status Bar

La status bar doit afficher:
- Mode actuel avec indicateur
- Hint pour toggle (Tab)

```
┌──────────────────────────────────────────────────────────────┐
│ cortex v1.2.3 │ Session: abc123 │ Model: claude-3.5 │ 📋 PLAN │
└──────────────────────────────────────────────────────────────┘
                                                      ↑ Mode indicator
```

### Spec Approval Dialog

Quand un plan est soumis en mode Spec:

```
┌─────────────────── Spec Plan Review ────────────────────┐
│                                                          │
│  # Add Dark Mode Feature                                 │
│                                                          │
│  ## Steps                                                │
│  1. Create theme context                                 │
│     - Create `src/theme.rs`                              │
│  2. Add toggle component                                 │
│     - Modify `src/settings.rs`                           │
│                                                          │
│  Files affected: 2                                       │
│                                                          │
│  [Enter] Approve and Build    [Esc] Reject              │
└──────────────────────────────────────────────────────────┘
```

## Sécurité

1. **Isolation des modes** - Plan/Spec ne peuvent JAMAIS écrire
2. **Validation côté serveur** - Vérifier le mode avant chaque outil
3. **Audit** - Logger les transitions de mode
4. **Timeout** - Les demandes d'approbation expirent

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Permettre l'écriture en mode Plan/Spec via des contournements
2. ❌ Auto-approuver les specs sans interaction utilisateur
3. ❌ Perdre le plan lors d'un crash
4. ❌ Permettre de changer de mode pendant une opération
5. ❌ Afficher un mauvais indicateur de mode

## Critères de Succès

- [ ] Toggle Tab fonctionne Build ↔ Plan ↔ Spec
- [ ] Indicateur visuel correct dans la status bar
- [ ] Plan mode bloque vraiment l'écriture
- [ ] Spec mode génère des plans structurés
- [ ] Approval dialog fonctionne
- [ ] Transition Spec → Build applique le plan
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| AgentMode extension | 0.5 jour |
| Spec system (plan, approval) | 1.5 jours |
| TUI toggle et indicator | 1 jour |
| Tool filtering | 0.5 jour |
| Approval dialog | 1 jour |
| Tests | 0.5 jour |
| **Total** | **5 jours** |

---

*Agent autonome - Pas de dépendance externe*
