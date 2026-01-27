# AGENT_7: Sessions & History Features

## Mission

Implémenter les fonctionnalités de gestion de sessions avancées incluant le partage, les favoris, la recherche et le filtrage par date.

## Contexte

**Source de référence:** AMELIORATIONS.md Sections 2.3, 4.4, 16.2.2, 16.2.8  
**IMPROVEMENTS_STATUS.md:** PR 38 (date filtering)  
**Priorité:** 🟡 Utile  
**Effort estimé:** 2-3 jours développeur  
**Dépendances internes:** cortex-resume/, cortex-storage/

## État Actuel dans cortex-cli

- `cortex-resume/` - Gestion des sessions existante
- `cortex-storage/` - Stockage des données
- ❌ Session sharing (/share)
- ❌ Favoris (/favorite)
- ❌ Recherche dans les sessions
- ❌ Filtrage par date

## Objectifs Spécifiques

### 1. Métadonnées de Session Étendues

Étendre les structures dans `cortex-storage/`:

```rust
// cortex-storage/src/session.rs

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMetadata {
    pub id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub title: Option<String>,
    pub summary: Option<String>,
    pub message_count: usize,
    pub model: String,
    pub project_path: Option<PathBuf>,
    
    // Nouveaux champs
    pub is_favorite: bool,
    pub tags: Vec<String>,
    pub share_url: Option<String>,
    pub share_expires_at: Option<DateTime<Utc>>,
}

impl SessionMetadata {
    pub fn new(id: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: id.into(),
            created_at: now,
            updated_at: now,
            title: None,
            summary: None,
            message_count: 0,
            model: String::new(),
            project_path: None,
            is_favorite: false,
            tags: Vec::new(),
            share_url: None,
            share_expires_at: None,
        }
    }
    
    pub fn mark_favorite(&mut self, favorite: bool) {
        self.is_favorite = favorite;
        self.updated_at = Utc::now();
    }
    
    pub fn add_tag(&mut self, tag: impl Into<String>) {
        let tag = tag.into();
        if !self.tags.contains(&tag) {
            self.tags.push(tag);
            self.updated_at = Utc::now();
        }
    }
    
    pub fn set_share(&mut self, url: String, expires_in: Duration) {
        self.share_url = Some(url);
        self.share_expires_at = Some(Utc::now() + chrono::Duration::from_std(expires_in).unwrap());
        self.updated_at = Utc::now();
    }
    
    pub fn is_share_valid(&self) -> bool {
        match (&self.share_url, &self.share_expires_at) {
            (Some(_), Some(expires)) => Utc::now() < *expires,
            (Some(_), None) => true, // Pas d'expiration
            _ => false,
        }
    }
}
```

### 2. Session Query/Filter

```rust
// cortex-storage/src/query.rs

use chrono::{DateTime, Utc, Duration};

#[derive(Debug, Clone, Default)]
pub struct SessionQuery {
    /// Recherche textuelle
    pub search: Option<String>,
    /// Filtrer par favoris
    pub favorites_only: bool,
    /// Filtrer par tags
    pub tags: Vec<String>,
    /// Filtrer par date de début
    pub from_date: Option<DateTime<Utc>>,
    /// Filtrer par date de fin
    pub to_date: Option<DateTime<Utc>>,
    /// Filtrer par projet
    pub project_path: Option<PathBuf>,
    /// Limiter les résultats
    pub limit: Option<usize>,
    /// Offset pour pagination
    pub offset: usize,
    /// Tri
    pub sort: SessionSort,
}

#[derive(Debug, Clone, Copy, Default)]
pub enum SessionSort {
    #[default]
    UpdatedDesc,
    UpdatedAsc,
    CreatedDesc,
    CreatedAsc,
    TitleAsc,
}

impl SessionQuery {
    pub fn new() -> Self {
        Self::default()
    }
    
    pub fn search(mut self, query: impl Into<String>) -> Self {
        self.search = Some(query.into());
        self
    }
    
    pub fn favorites(mut self) -> Self {
        self.favorites_only = true;
        self
    }
    
    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.push(tag.into());
        self
    }
    
    pub fn from(mut self, date: DateTime<Utc>) -> Self {
        self.from_date = Some(date);
        self
    }
    
    pub fn to(mut self, date: DateTime<Utc>) -> Self {
        self.to_date = Some(date);
        self
    }
    
    /// Raccourci pour "today"
    pub fn today(self) -> Self {
        let now = Utc::now();
        let start = now.date_naive().and_hms_opt(0, 0, 0).unwrap();
        self.from(start.and_utc())
    }
    
    /// Raccourci pour "this week"
    pub fn this_week(self) -> Self {
        let now = Utc::now();
        let start = now - Duration::days(7);
        self.from(start)
    }
    
    /// Raccourci pour "this month"
    pub fn this_month(self) -> Self {
        let now = Utc::now();
        let start = now - Duration::days(30);
        self.from(start)
    }
    
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        self
    }
    
    pub fn sort_by(mut self, sort: SessionSort) -> Self {
        self.sort = sort;
        self
    }
    
    /// Applique le filtre à une session
    pub fn matches(&self, session: &SessionMetadata) -> bool {
        // Favoris
        if self.favorites_only && !session.is_favorite {
            return false;
        }
        
        // Tags
        if !self.tags.is_empty() {
            if !self.tags.iter().any(|t| session.tags.contains(t)) {
                return false;
            }
        }
        
        // Date de début
        if let Some(from) = self.from_date {
            if session.updated_at < from {
                return false;
            }
        }
        
        // Date de fin
        if let Some(to) = self.to_date {
            if session.updated_at > to {
                return false;
            }
        }
        
        // Projet
        if let Some(ref project) = self.project_path {
            if session.project_path.as_ref() != Some(project) {
                return false;
            }
        }
        
        // Recherche textuelle
        if let Some(ref search) = self.search {
            let search_lower = search.to_lowercase();
            let matches = session.title.as_ref()
                .map(|t| t.to_lowercase().contains(&search_lower))
                .unwrap_or(false)
                || session.summary.as_ref()
                    .map(|s| s.to_lowercase().contains(&search_lower))
                    .unwrap_or(false)
                || session.id.to_lowercase().contains(&search_lower);
            
            if !matches {
                return false;
            }
        }
        
        true
    }
}
```

### 3. Session Store avec Query

```rust
// cortex-storage/src/store.rs

pub struct SessionStore {
    base_path: PathBuf,
}

impl SessionStore {
    pub fn new(base_path: impl Into<PathBuf>) -> Self {
        Self { base_path: base_path.into() }
    }
    
    /// Liste les sessions avec filtrage
    pub async fn query(&self, query: &SessionQuery) -> Result<Vec<SessionMetadata>, StoreError> {
        let mut sessions = self.list_all_metadata().await?;
        
        // Filtrer
        sessions.retain(|s| query.matches(s));
        
        // Trier
        match query.sort {
            SessionSort::UpdatedDesc => sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at)),
            SessionSort::UpdatedAsc => sessions.sort_by(|a, b| a.updated_at.cmp(&b.updated_at)),
            SessionSort::CreatedDesc => sessions.sort_by(|a, b| b.created_at.cmp(&a.created_at)),
            SessionSort::CreatedAsc => sessions.sort_by(|a, b| a.created_at.cmp(&b.created_at)),
            SessionSort::TitleAsc => sessions.sort_by(|a, b| {
                a.title.as_deref().unwrap_or("").cmp(b.title.as_deref().unwrap_or(""))
            }),
        }
        
        // Offset et limit
        let sessions: Vec<_> = sessions
            .into_iter()
            .skip(query.offset)
            .take(query.limit.unwrap_or(usize::MAX))
            .collect();
        
        Ok(sessions)
    }
    
    /// Marque une session comme favorite
    pub async fn toggle_favorite(&self, session_id: &str) -> Result<bool, StoreError> {
        let mut metadata = self.get_metadata(session_id).await?;
        metadata.mark_favorite(!metadata.is_favorite);
        self.save_metadata(&metadata).await?;
        Ok(metadata.is_favorite)
    }
    
    /// Génère un lien de partage
    pub async fn share(&self, session_id: &str, expires_in: Duration) -> Result<String, StoreError> {
        let mut metadata = self.get_metadata(session_id).await?;
        
        // Générer un token unique
        let share_token = generate_share_token();
        let share_url = format!("https://cortex.ai/share/{}", share_token);
        
        metadata.set_share(share_url.clone(), expires_in);
        self.save_metadata(&metadata).await?;
        
        // Copier les données pour le partage
        self.create_share_snapshot(session_id, &share_token).await?;
        
        Ok(share_url)
    }
    
    async fn create_share_snapshot(&self, session_id: &str, token: &str) -> Result<(), StoreError> {
        // Copier les messages de la session vers le dossier de partage
        let session_path = self.session_path(session_id);
        let share_path = self.share_path(token);
        
        tokio::fs::create_dir_all(&share_path).await?;
        
        // Copier les fichiers nécessaires (messages, metadata)
        for entry in ["messages.json", "metadata.json"].iter() {
            let src = session_path.join(entry);
            let dst = share_path.join(entry);
            if src.exists() {
                tokio::fs::copy(&src, &dst).await?;
            }
        }
        
        Ok(())
    }
}

fn generate_share_token() -> String {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let bytes: [u8; 16] = rng.gen();
    base64::encode_config(bytes, base64::URL_SAFE_NO_PAD)
}
```

### 4. Commandes CLI Sessions

Étendre `cortex-cli/src/commands/sessions.rs`:

```rust
use clap::{Args, Subcommand};

#[derive(Args)]
pub struct SessionsCommand {
    #[command(subcommand)]
    pub command: Option<SessionsSubcommand>,
    
    /// Afficher toutes les sessions
    #[arg(long)]
    pub all: bool,
    
    /// Filtrer par favoris uniquement
    #[arg(long)]
    pub favorites: bool,
    
    /// Filtrer par date (today, week, month, ou YYYY-MM-DD)
    #[arg(long)]
    pub date: Option<String>,
    
    /// Rechercher dans les sessions
    #[arg(long, short)]
    pub search: Option<String>,
    
    /// Limiter le nombre de résultats
    #[arg(long, short)]
    pub limit: Option<usize>,
}

#[derive(Subcommand)]
pub enum SessionsSubcommand {
    /// Marquer une session comme favorite
    Favorite {
        /// ID de la session
        session_id: String,
    },
    /// Partager une session
    Share {
        /// ID de la session
        session_id: String,
        /// Durée de validité (ex: "7d", "24h")
        #[arg(long, default_value = "7d")]
        expires: String,
    },
    /// Supprimer une session
    Delete {
        /// ID de la session
        session_id: String,
        /// Forcer sans confirmation
        #[arg(long)]
        force: bool,
    },
}

pub async fn execute(cmd: SessionsCommand, store: &SessionStore) -> Result<()> {
    match cmd.command {
        Some(SessionsSubcommand::Favorite { session_id }) => {
            let is_favorite = store.toggle_favorite(&session_id).await?;
            if is_favorite {
                println!("⭐ Session marked as favorite");
            } else {
                println!("Session unfavorited");
            }
        }
        Some(SessionsSubcommand::Share { session_id, expires }) => {
            let duration = parse_duration(&expires)?;
            let url = store.share(&session_id, duration).await?;
            println!("🔗 Share URL: {}", url);
            println!("Expires in: {}", expires);
            
            // Copier dans le presse-papiers si possible
            if let Err(e) = copy_to_clipboard(&url) {
                println!("(Couldn't copy to clipboard: {})", e);
            } else {
                println!("Copied to clipboard!");
            }
        }
        Some(SessionsSubcommand::Delete { session_id, force }) => {
            if !force {
                print!("Are you sure you want to delete session {}? [y/N] ", session_id);
                std::io::stdout().flush()?;
                let mut input = String::new();
                std::io::stdin().read_line(&mut input)?;
                if !input.trim().eq_ignore_ascii_case("y") {
                    println!("Cancelled");
                    return Ok(());
                }
            }
            store.delete(&session_id).await?;
            println!("Session deleted");
        }
        None => {
            // Liste des sessions avec filtres
            let mut query = SessionQuery::new();
            
            if cmd.favorites {
                query = query.favorites();
            }
            
            if let Some(ref search) = cmd.search {
                query = query.search(search);
            }
            
            if let Some(ref date) = cmd.date {
                query = apply_date_filter(query, date)?;
            }
            
            if let Some(limit) = cmd.limit {
                query = query.limit(limit);
            } else if !cmd.all {
                query = query.limit(10);
            }
            
            let sessions = store.query(&query).await?;
            print_sessions(&sessions);
        }
    }
    
    Ok(())
}

fn apply_date_filter(query: SessionQuery, date: &str) -> Result<SessionQuery> {
    match date.to_lowercase().as_str() {
        "today" => Ok(query.today()),
        "week" | "thisweek" => Ok(query.this_week()),
        "month" | "thismonth" => Ok(query.this_month()),
        _ => {
            // Parse YYYY-MM-DD
            let date = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")?;
            let start = date.and_hms_opt(0, 0, 0).unwrap().and_utc();
            let end = date.and_hms_opt(23, 59, 59).unwrap().and_utc();
            Ok(query.from(start).to(end))
        }
    }
}

fn print_sessions(sessions: &[SessionMetadata]) {
    if sessions.is_empty() {
        println!("No sessions found");
        return;
    }
    
    for session in sessions {
        let fav = if session.is_favorite { "⭐" } else { "  " };
        let title = session.title.as_deref().unwrap_or("(untitled)");
        let date = session.updated_at.format("%Y-%m-%d %H:%M");
        
        println!("{} {} - {} [{}]", fav, session.id.chars().take(8).collect::<String>(), title, date);
    }
}
```

### 5. Commandes TUI

```rust
// cortex-commands/src/builtin/share_cmd.rs

/// /share - Partage la session courante
pub struct ShareCommand;

impl ShareCommand {
    pub async fn execute(&self, session: &Session, store: &SessionStore) -> Result<String> {
        let duration = Duration::from_secs(7 * 24 * 60 * 60); // 7 jours
        let url = store.share(&session.id, duration).await?;
        
        // Copier dans le presse-papiers
        let _ = copy_to_clipboard(&url);
        
        Ok(format!("Share URL copied to clipboard: {}", url))
    }
}

// cortex-commands/src/builtin/favorite_cmd.rs

/// /favorite - Toggle le statut favori de la session
pub struct FavoriteCommand;

impl FavoriteCommand {
    pub async fn execute(&self, session: &Session, store: &SessionStore) -> Result<String> {
        let is_favorite = store.toggle_favorite(&session.id).await?;
        
        if is_favorite {
            Ok("⭐ Session marked as favorite".to_string())
        } else {
            Ok("Session removed from favorites".to_string())
        }
    }
}
```

## Fichiers à Créer

```
cortex-storage/src/
├── session.rs  # Étendre ou créer
├── query.rs

cortex-commands/src/builtin/
├── share_cmd.rs
├── favorite_cmd.rs
```

## Fichiers à Modifier

1. `cortex-storage/src/lib.rs` - Exports
2. `cortex-storage/src/store.rs` - Ajouter méthodes
3. `cortex-cli/src/commands/sessions.rs` - Nouvelles options
4. `cortex-commands/src/builtin/mod.rs` - Enregistrer commandes

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_session_query_favorites() {
        let query = SessionQuery::new().favorites();
        
        let fav = SessionMetadata { is_favorite: true, ..Default::default() };
        let not_fav = SessionMetadata { is_favorite: false, ..Default::default() };
        
        assert!(query.matches(&fav));
        assert!(!query.matches(&not_fav));
    }
    
    #[test]
    fn test_session_query_date_range() {
        let now = Utc::now();
        let query = SessionQuery::new()
            .from(now - Duration::days(7))
            .to(now);
        
        let recent = SessionMetadata { 
            updated_at: now - Duration::days(3), 
            ..Default::default() 
        };
        let old = SessionMetadata { 
            updated_at: now - Duration::days(30), 
            ..Default::default() 
        };
        
        assert!(query.matches(&recent));
        assert!(!query.matches(&old));
    }
    
    #[test]
    fn test_session_query_search() {
        let query = SessionQuery::new().search("test");
        
        let matching = SessionMetadata { 
            title: Some("Test session".into()), 
            ..Default::default() 
        };
        let not_matching = SessionMetadata { 
            title: Some("Other".into()), 
            ..Default::default() 
        };
        
        assert!(query.matches(&matching));
        assert!(!query.matches(&not_matching));
    }
    
    #[tokio::test]
    async fn test_toggle_favorite() {
        let store = SessionStore::new(temp_dir());
        
        let session = SessionMetadata::new("test-1");
        store.save_metadata(&session).await.unwrap();
        
        assert!(store.toggle_favorite("test-1").await.unwrap());
        assert!(!store.toggle_favorite("test-1").await.unwrap());
    }
}
```

## Sécurité

1. **Tokens de partage** - Générés de manière cryptographiquement sûre
2. **Expiration** - Les liens de partage expirent
3. **Pas de données sensibles** - Ne pas inclure les clés API dans les partages
4. **Validation des paths** - Éviter path traversal

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Partager des sessions contenant des secrets
2. ❌ Liens de partage sans expiration
3. ❌ Tokens prévisibles
4. ❌ Supprimer sans confirmation (sauf --force)
5. ❌ Exposer les chemins locaux dans les partages

## Critères de Succès

- [ ] `cortex sessions --favorites` liste les favoris
- [ ] `cortex sessions --date today` filtre par date
- [ ] `cortex sessions --search "query"` recherche
- [ ] `/share` génère un lien et le copie
- [ ] `/favorite` toggle le statut
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| SessionMetadata extension | 0.5 jour |
| SessionQuery | 0.5 jour |
| Store methods | 0.5 jour |
| CLI commands | 0.5 jour |
| TUI commands | 0.5 jour |
| Tests | 0.5 jour |
| **Total** | **3 jours** |

---

*Agent autonome - Pas de dépendance externe*
