# AGENT_2: Task DAG System

## Mission

Implémenter un système de gestion de tâches avec graphe orienté acyclique (DAG), persistance sur filesystem, et exécution parallèle de tâches indépendantes.

## Contexte

**Priorité:** 🔴 Critique  
**Effort estimé:** 5-6 jours développeur  
**Présent dans:** Claude Code (v2.1.16+)

## État Actuel dans cortex-cli

### Ce qui existe déjà ✅

- `cortex-agents/routing.rs` a:
  - `TaskInfo` struct avec description, reading/writing paths
  - `has_file_conflict()` pour détecter conflits
  - `decide_routing()` pour recommandations

### Ce qui manque ❌

- Graphe de dépendances (DAG)
- Persistance sur filesystem
- Hydration entre sessions
- Exécution parallèle coordonnée
- Détection de cycles

## Objectifs Spécifiques

### 1. Task DAG Core

```rust
// cortex-agents/src/task/dag.rs

use std::collections::{HashMap, HashSet, VecDeque};
use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::algo::toposort;

pub type TaskId = String;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub id: TaskId,
    pub description: String,
    pub status: TaskStatus,
    pub reading_paths: Vec<PathBuf>,
    pub writing_paths: Vec<PathBuf>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    pub metadata: HashMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    InProgress,
    Completed,
    Failed(String),
    Blocked,
}

pub struct TaskDag {
    graph: DiGraph<Task, ()>,
    id_to_node: HashMap<TaskId, NodeIndex>,
}

impl TaskDag {
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
            id_to_node: HashMap::new(),
        }
    }
    
    /// Ajoute une tâche au DAG
    pub fn add_task(&mut self, task: Task) -> TaskId {
        let id = task.id.clone();
        let node = self.graph.add_node(task);
        self.id_to_node.insert(id.clone(), node);
        id
    }
    
    /// Ajoute une dépendance: `task` dépend de `depends_on`
    pub fn add_dependency(&mut self, task: &TaskId, depends_on: &TaskId) -> Result<()> {
        let task_node = self.id_to_node.get(task).ok_or(DagError::TaskNotFound)?;
        let dep_node = self.id_to_node.get(depends_on).ok_or(DagError::TaskNotFound)?;
        
        // Ajouter l'edge
        self.graph.add_edge(*dep_node, *task_node, ());
        
        // Vérifier qu'il n'y a pas de cycle
        if toposort(&self.graph, None).is_err() {
            // Retirer l'edge et retourner erreur
            self.graph.remove_edge(self.graph.find_edge(*dep_node, *task_node).unwrap());
            return Err(DagError::CycleDetected);
        }
        
        Ok(())
    }
    
    /// Retourne les tâches prêtes à exécuter (toutes dépendances complétées)
    pub fn get_ready_tasks(&self) -> Vec<&Task> {
        self.graph.node_indices()
            .filter_map(|node| {
                let task = &self.graph[node];
                if task.status != TaskStatus::Pending {
                    return None;
                }
                
                // Vérifier que toutes les dépendances sont complétées
                let all_deps_complete = self.graph
                    .neighbors_directed(node, petgraph::Direction::Incoming)
                    .all(|dep| self.graph[dep].status == TaskStatus::Completed);
                
                if all_deps_complete {
                    Some(task)
                } else {
                    None
                }
            })
            .collect()
    }
    
    /// Marque une tâche comme complétée
    pub fn mark_completed(&mut self, id: &TaskId) -> Result<()> {
        let node = self.id_to_node.get(id).ok_or(DagError::TaskNotFound)?;
        self.graph[*node].status = TaskStatus::Completed;
        self.graph[*node].completed_at = Some(Utc::now());
        Ok(())
    }
    
    /// Retourne l'ordre topologique des tâches
    pub fn topological_order(&self) -> Result<Vec<TaskId>> {
        toposort(&self.graph, None)
            .map(|nodes| nodes.iter().map(|n| self.graph[*n].id.clone()).collect())
            .map_err(|_| DagError::CycleDetected)
    }
    
    /// Détecte les conflits de fichiers entre tâches parallélisables
    pub fn detect_conflicts(&self, tasks: &[TaskId]) -> Vec<(TaskId, TaskId, PathBuf)> {
        let mut conflicts = Vec::new();
        for (i, id1) in tasks.iter().enumerate() {
            for id2 in tasks.iter().skip(i + 1) {
                if let (Some(n1), Some(n2)) = (self.id_to_node.get(id1), self.id_to_node.get(id2)) {
                    let t1 = &self.graph[*n1];
                    let t2 = &self.graph[*n2];
                    for path in t1.writing_paths.iter() {
                        if t2.writing_paths.contains(path) || t2.reading_paths.contains(path) {
                            conflicts.push((id1.clone(), id2.clone(), path.clone()));
                        }
                    }
                }
            }
        }
        conflicts
    }
}
```

### 2. Persistence Layer

```rust
// cortex-agents/src/task/persistence.rs

use std::path::PathBuf;
use tokio::fs;

const TASKS_DIR: &str = ".cortex/tasks";

pub struct TaskPersistence {
    base_path: PathBuf,
    session_id: String,
}

impl TaskPersistence {
    pub fn new(workspace: &Path, session_id: &str) -> Self {
        Self {
            base_path: workspace.join(TASKS_DIR),
            session_id: session_id.to_string(),
        }
    }
    
    /// Sauvegarde le DAG sur disque
    pub async fn save(&self, dag: &TaskDag) -> Result<()> {
        let path = self.dag_path();
        fs::create_dir_all(path.parent().unwrap()).await?;
        
        let serialized = serde_json::to_string_pretty(&dag.to_serializable())?;
        fs::write(&path, serialized).await?;
        Ok(())
    }
    
    /// Charge le DAG depuis le disque
    pub async fn load(&self) -> Result<Option<TaskDag>> {
        let path = self.dag_path();
        if !path.exists() {
            return Ok(None);
        }
        
        let content = fs::read_to_string(&path).await?;
        let serializable: SerializableDag = serde_json::from_str(&content)?;
        Ok(Some(TaskDag::from_serializable(serializable)?))
    }
    
    /// Supprime les données de tâches
    pub async fn clear(&self) -> Result<()> {
        let path = self.dag_path();
        if path.exists() {
            fs::remove_file(&path).await?;
        }
        Ok(())
    }
    
    fn dag_path(&self) -> PathBuf {
        self.base_path.join(format!("{}.json", self.session_id))
    }
}

#[derive(Serialize, Deserialize)]
struct SerializableDag {
    tasks: Vec<Task>,
    edges: Vec<(TaskId, TaskId)>,
}
```

### 3. Hydration System

```rust
// cortex-agents/src/task/hydration.rs

/// Hydrate le DAG depuis une session précédente
pub async fn hydrate_from_session(
    persistence: &TaskPersistence,
    new_session_id: &str,
) -> Result<TaskDag> {
    // Charger le DAG existant
    let mut dag = persistence.load().await?.unwrap_or_default();
    
    // Réinitialiser les tâches en cours (pas complétées)
    for task in dag.tasks_mut() {
        if task.status == TaskStatus::InProgress {
            task.status = TaskStatus::Pending;
        }
    }
    
    // Sauvegarder avec le nouveau session ID
    let new_persistence = TaskPersistence::new(
        persistence.base_path.parent().unwrap(),
        new_session_id,
    );
    new_persistence.save(&dag).await?;
    
    Ok(dag)
}

/// Vérifie si des tâches ont des fichiers modifiés depuis la dernière session
pub async fn check_stale_tasks(dag: &TaskDag) -> Vec<TaskId> {
    let mut stale = Vec::new();
    
    for task in dag.tasks() {
        if task.status == TaskStatus::Completed {
            // Vérifier si les fichiers ont changé
            for path in &task.writing_paths {
                if let Ok(metadata) = fs::metadata(path).await {
                    if let Ok(modified) = metadata.modified() {
                        let modified: DateTime<Utc> = modified.into();
                        if let Some(completed) = task.completed_at {
                            if modified > completed {
                                stale.push(task.id.clone());
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    
    stale
}
```

### 4. Parallel Executor

```rust
// cortex-agents/src/task/executor.rs

use futures::stream::{FuturesUnordered, StreamExt};

pub struct TaskExecutor {
    dag: TaskDag,
    persistence: TaskPersistence,
    max_parallel: usize,
}

impl TaskExecutor {
    /// Exécute toutes les tâches dans le bon ordre
    pub async fn execute_all<F, Fut>(&mut self, execute_task: F) -> Result<()>
    where
        F: Fn(Task) -> Fut + Clone + Send + Sync,
        Fut: Future<Output = Result<()>> + Send,
    {
        loop {
            let ready = self.dag.get_ready_tasks();
            if ready.is_empty() {
                // Vérifier s'il reste des tâches non-complétées
                if self.dag.has_pending_tasks() {
                    return Err(ExecutorError::DeadlockDetected);
                }
                break;
            }
            
            // Limiter le parallélisme
            let batch: Vec<_> = ready.into_iter()
                .take(self.max_parallel)
                .cloned()
                .collect();
            
            // Exécuter en parallèle
            let mut futures = FuturesUnordered::new();
            for task in batch {
                let task_id = task.id.clone();
                self.dag.mark_in_progress(&task_id)?;
                
                let execute = execute_task.clone();
                futures.push(async move {
                    let result = execute(task).await;
                    (task_id, result)
                });
            }
            
            // Attendre les résultats
            while let Some((task_id, result)) = futures.next().await {
                match result {
                    Ok(()) => self.dag.mark_completed(&task_id)?,
                    Err(e) => self.dag.mark_failed(&task_id, e.to_string())?,
                }
                self.persistence.save(&self.dag).await?;
            }
        }
        
        Ok(())
    }
}
```

## Fichiers à Créer

```
cortex-agents/src/
├── task/
│   ├── mod.rs
│   ├── dag.rs          # TaskDag core
│   ├── persistence.rs  # Sauvegarde/chargement
│   ├── hydration.rs    # Restauration entre sessions
│   ├── executor.rs     # Exécution parallèle
│   └── error.rs        # Erreurs spécifiques
```

## Fichiers à Modifier

1. `cortex-agents/src/lib.rs` - Export du module task
2. `cortex-agents/Cargo.toml` - Ajouter petgraph, chrono

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_dag_add_tasks() {
        let mut dag = TaskDag::new();
        let id1 = dag.add_task(Task::new("Task 1"));
        let id2 = dag.add_task(Task::new("Task 2"));
        assert_eq!(dag.len(), 2);
    }
    
    #[test]
    fn test_dag_dependencies() {
        let mut dag = TaskDag::new();
        let id1 = dag.add_task(Task::new("Task 1"));
        let id2 = dag.add_task(Task::new("Task 2"));
        dag.add_dependency(&id2, &id1).unwrap();
        
        let ready = dag.get_ready_tasks();
        assert_eq!(ready.len(), 1);
        assert_eq!(ready[0].id, id1);
    }
    
    #[test]
    fn test_dag_cycle_detection() {
        let mut dag = TaskDag::new();
        let id1 = dag.add_task(Task::new("Task 1"));
        let id2 = dag.add_task(Task::new("Task 2"));
        dag.add_dependency(&id2, &id1).unwrap();
        assert!(dag.add_dependency(&id1, &id2).is_err());
    }
    
    #[test]
    fn test_topological_order() {
        let mut dag = TaskDag::new();
        let id1 = dag.add_task(Task::new("A"));
        let id2 = dag.add_task(Task::new("B"));
        let id3 = dag.add_task(Task::new("C"));
        dag.add_dependency(&id2, &id1).unwrap();
        dag.add_dependency(&id3, &id2).unwrap();
        
        let order = dag.topological_order().unwrap();
        assert_eq!(order, vec![id1, id2, id3]);
    }
    
    #[tokio::test]
    async fn test_persistence_roundtrip() {
        let dir = tempdir::TempDir::new("test").unwrap();
        let persistence = TaskPersistence::new(dir.path(), "session1");
        
        let mut dag = TaskDag::new();
        dag.add_task(Task::new("Test task"));
        persistence.save(&dag).await.unwrap();
        
        let loaded = persistence.load().await.unwrap().unwrap();
        assert_eq!(loaded.len(), 1);
    }
}
```

## Critères de Succès

- [ ] DAG gère correctement les dépendances
- [ ] Détection de cycles fonctionne
- [ ] Tâches prêtes correctement identifiées
- [ ] Persistance fonctionne
- [ ] Hydration entre sessions fonctionne
- [ ] Exécution parallèle respecte les dépendances
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| TaskDag core | 1.5 jours |
| Persistence | 1 jour |
| Hydration | 1 jour |
| Parallel executor | 1 jour |
| Tests et documentation | 1 jour |
| **Total** | **5.5 jours** |

---

*Agent autonome - Pas de dépendance externe*
