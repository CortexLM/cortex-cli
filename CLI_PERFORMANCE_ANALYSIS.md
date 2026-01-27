# Analyse de Performance du CLI Cortex

**Date**: 2026-01-27  
**Problème signalé**: Le CLI met ~5 secondes à démarrer alors qu'il était instantané avant

---

## 📊 Résumé Exécutif

| Source du problème | Impact estimé | Priorité |
|-------------------|---------------|----------|
| Dépendances lourdes (linker, TUI libs) | 🔴 ~2-3s | Haute |
| Initialisations synchrones au démarrage | 🟠 ~1-2s | Haute |
| Process hardening (#[ctor]) | 🟡 ~0.1-0.3s | Moyenne |
| Custom command scanning | 🟡 ~0.2-0.5s | Moyenne |
| Authentication validation | 🟠 ~0.5-1s | Haute |

---

## 🔍 Analyse Détaillée

### 1. **Arbre de Dépendances Lourd** 🔴

Le `cortex-cli` tire une chaîne de dépendances massive:

```
cortex-cli
├── cortex-engine (ÉNORME - 60+ dépendances)
│   ├── chromiumoxide (headless browser - 🔴 TRÈS LOURD)
│   ├── tiktoken-rs (tokenizer - initialisation lente)
│   ├── tree-sitter + grammars
│   ├── reqwest (HTTP client)
│   ├── mdns-sd (mDNS discovery)
│   └── 50+ autres crates...
├── cortex-tui
│   ├── ratatui
│   ├── crossterm
│   └── cortex-core (syntex highlighting, image)
└── cortex-common
    └── reqwest (blocking feature!)
```

**Problèmes identifiés:**
- `chromiumoxide` est une dépendance pour le headless browser, mais 99% des commandes n'en ont pas besoin
- `tiktoken-rs` charge des données de tokenizer au premier usage (lazy, mais inclut du code lourd)
- `reqwest` avec feature `blocking` dans cortex-common - duplication du runtime

### 2. **Initialisations au Démarrage** 🔴

Dans `main.rs`, plusieurs opérations se font de manière synchrone:

```rust
// main.rs:763 - #[ctor] avant main()
#[cfg(not(debug_assertions))]
#[ctor::ctor]
fn pre_main_hardening() {
    cortex_process_hardening::pre_main_hardening();  // Appels système
}

// main.rs - Dans main()
let cli = Cli::parse();  // Parsing CLI (rapide)

// run_tui() - Initialisations lourdes
let _custom_registry = cortex_engine::init_custom_command_registry(...);
if let Err(e) = _custom_registry.scan().await {  // Scan du système de fichiers
    ...
}
```

### 3. **Authentication Flow Coûteux** 🟠

Dans `app_runner.rs:run_direct_provider()`:

```rust
// Ligne ~450 - Charge les credentials
let mut provider_manager = ProviderManager::load()?;

// Ligne ~460 - Charge token du keyring
if let Some(token) = cortex_login::get_auth_token() { ... }

// Ligne ~470 - Charge config d'auth
let auth_status = load_auth(&cortex_home, ...);

// Ligne ~520 - VALIDATION RÉSEAU!
match provider_manager.validate_session().await {
    // Appel HTTP au serveur pour valider le token
}
```

**Le `validate_session()` fait un appel réseau à chaque démarrage!**

### 4. **Custom Command Registry Scan** 🟡

Le scan des commandes custom parcourt le système de fichiers:

```rust
// custom_command/registry.rs
pub async fn scan(&self) -> Result<Vec<CustomCommand>> {
    // Scan ~/.cortex/commands/
    if project_dir.exists() {
        let commands = scan_directory(project_dir, ...)?;  // I/O disque
    }
    // Scan .cortex/commands/
    if self.personal_dir.exists() {
        let commands = scan_directory(&self.personal_dir, ...)?;
    }
}
```

### 5. **Config Loading Chain** 🟡

La config est chargée de manière synchrone avec plusieurs accès fichier:

```rust
// config/mod.rs - Config::default()
impl Default for Config {
    fn default() -> Self {
        let cortex_home = find_cortex_home()?;  // Résolution de chemin
        ...
        cwd: std::env::current_dir()?,
    }
}
```

---

## 🔧 Recommandations de Correction

### Priorité 1: **Différer la validation d'authentification** ⚡

```rust
// AVANT (dans app_runner.rs)
match provider_manager.validate_session().await {
    Ok(true) => { ... }
    Ok(false) => { ... }  // Bloque si invalide
}

// APRÈS - Validation en background
tokio::spawn(async move {
    if let Err(e) = validate_session_background(&provider_manager).await {
        tracing::warn!("Session validation failed: {}", e);
    }
});
```

### Priorité 2: **Lazy Loading des Dépendances Lourdes** ⚡

Créer des feature flags pour isoler les dépendances:

```toml
# cortex-engine/Cargo.toml
[features]
default = ["core"]
core = []  # Fonctionnalités de base seulement
browser = ["chromiumoxide"]  # Uniquement si nécessaire
full = ["browser", "mcp", "tokenizer"]

[dependencies]
chromiumoxide = { version = "0.7", optional = true }
tiktoken-rs = { version = "0.6", optional = true }
```

### Priorité 3: **Différer le Scan des Commandes Custom** ⚡

```rust
// AVANT
let _custom_registry = cortex_engine::init_custom_command_registry(...);
_custom_registry.scan().await?;  // Bloque le démarrage

// APRÈS - Scan en background
let custom_registry = cortex_engine::init_custom_command_registry(...);
tokio::spawn(async move {
    if let Err(e) = custom_registry.scan().await {
        tracing::warn!("Custom command scan failed: {}", e);
    }
});
```

### Priorité 4: **Optimiser le Process Hardening** ⚡

```rust
// AVANT - Synchrone dans #[ctor]
#[ctor::ctor]
fn pre_main_hardening() {
    cortex_process_hardening::pre_main_hardening();
}

// APRÈS - Asynchrone après le parsing
async fn main() {
    let cli = Cli::parse();  // Rapide
    
    // Hardening seulement si nécessaire (pas pour --help)
    if !matches!(&cli.command, Some(Commands::Completion(_))) {
        tokio::spawn(async {
            cortex_process_hardening::pre_main_hardening();
        });
    }
}
```

### Priorité 5: **Caching de la Config** ⚡

```rust
// Utiliser un cache pour éviter les lectures répétées
static CONFIG_CACHE: OnceLock<Config> = OnceLock::new();

pub fn get_cached_config() -> &'static Config {
    CONFIG_CACHE.get_or_init(|| Config::default())
}
```

### Priorité 6: **Supprimer reqwest blocking** ⚡

```toml
# cortex-common/Cargo.toml - AVANT
reqwest = { workspace = true, features = ["blocking"] }

# APRÈS - Utiliser async partout
reqwest = { workspace = true }
```

---

## 📈 Estimations d'Amélioration

| Correction | Gain Estimé | Effort |
|------------|-------------|--------|
| Différer validate_session() | ~0.5-1s | Faible |
| Lazy loading chromiumoxide | ~1-2s | Moyen |
| Background custom command scan | ~0.2-0.5s | Faible |
| Hardening conditionnel | ~0.1-0.3s | Faible |
| Config caching | ~0.1s | Faible |

**Total estimé**: 2-4 secondes de gain possible

---

## 🔬 Commandes pour Mesurer

```bash
# Mesurer le temps de démarrage
time ./target/release/Cortex --help

# Profiling avec perf (Linux)
perf record ./target/release/Cortex --help
perf report

# Flamegraph
cargo install flamegraph
cargo flamegraph --bin Cortex -- --help

# Analyse des dépendances
cargo tree -p cortex-cli --no-dedupe | head -100

# Temps de compilation par crate
cargo build -p cortex-cli --timings
```

---

## 🎯 Actions Immédiates Recommandées

1. **URGENT**: Déplacer `validate_session()` en background (gain ~1s)
2. **URGENT**: Différer le scan des commandes custom (gain ~0.3s)
3. **MOYEN TERME**: Ajouter feature flags pour chromiumoxide et tiktoken
4. **LONG TERME**: Refactorer cortex-engine en crates plus petits

---

## 📝 Notes Supplémentaires

- Le binaire de release compilé est probablement très gros à cause des dépendances
- Vérifier `cargo bloat` pour identifier les contributeurs à la taille binaire
- Considérer l'utilisation de `#[cold]` pour les chemins de code rarement utilisés
- Le linker (mold/lld) peut aider pour le temps de link, mais pas pour le runtime
