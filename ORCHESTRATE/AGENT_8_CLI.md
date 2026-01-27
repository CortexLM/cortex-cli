# AGENT_8: CLI Help & Validation Improvements

## Mission

Améliorer les textes d'aide CLI, ajouter des validations manquantes, et implémenter les améliorations documentées dans IMPROVEMENTS_STATUS.md.

## Contexte

**Source de référence:** IMPROVEMENTS_STATUS.md  
**Priorité:** 🟡 Utile  
**Effort estimé:** 2-3 jours développeur  
**Dépendances internes:** cortex-cli/

## État Actuel dans cortex-cli

Selon IMPROVEMENTS_STATUS.md, 32 PRs sur 61 sont manquants. Cet agent se concentre sur:
- Group A: CLI Help Text (11 manquants)
- Group B: Validation (4 manquants)
- Quelques items de Group C

## Objectifs Spécifiques

### 1. Help Text Improvements (Group A)

#### PR 74 - Valid approval policy values

```rust
// cortex-cli/src/main.rs
#[arg(
    long,
    help = "Approval policy for tool execution.\n\
            Valid values:\n  \
            - 'ask': Always ask for approval (default)\n  \
            - 'medium': Ask for destructive operations\n  \
            - 'low': Ask only for dangerous operations\n  \
            - 'yolo': Never ask (use with caution)"
)]
ask_for_approval: Option<ApprovalPolicy>,
```

#### PR 67 - Clarify --full-auto

```rust
#[arg(
    long,
    help = "Enable fully automatic execution in a sandboxed environment.\n\n\
            This combines:\n  \
            - Workspace-write sandbox mode\n  \
            - Low approval policy (ask only for dangerous ops)\n  \
            - Automatic retries on transient errors\n\n\
            ⚠️  Use only in isolated environments or containers."
)]
full_auto: bool,
```

#### PR 63 - JSON Schema help

```rust
#[arg(
    long,
    value_name = "FILE",
    help = "JSON Schema file for structured output.\n\n\
            The schema must be a valid JSON Schema (draft-07 or later).\n\
            Example schema:\n\
            {\n  \
              \"type\": \"object\",\n  \
              \"properties\": {\n    \
                \"summary\": { \"type\": \"string\" },\n    \
                \"issues\": { \"type\": \"array\", \"items\": { \"type\": \"string\" } }\n  \
              },\n  \
              \"required\": [\"summary\"]\n\
            }"
)]
output_schema: Option<PathBuf>,
```

#### PR 61 - Data loss warning for --force

```rust
// cortex-cli/src/commands/pr.rs
#[arg(
    long,
    help = "Force operation without confirmation.\n\n\
            ⚠️  WARNING: This may cause data loss!\n\
            - Overwrites existing changes\n\
            - Skips safety checks\n\
            - Cannot be undone"
)]
force: bool,
```

#### PR 56 - PR review automation help

```rust
#[arg(
    long,
    help = "Include PR review automation.\n\n\
            When enabled, the agent will:\n  \
            - Review changes against the base branch\n  \
            - Check for common issues (security, style, performance)\n  \
            - Add review comments to the PR\n  \
            - Suggest improvements"
)]
pr_review: bool,
```

#### PR 55 - OSS providers list

```rust
#[arg(
    long,
    help = "Use open-source/self-hosted models instead of cloud APIs.\n\n\
            Supported providers:\n  \
            - ollama: Local models via Ollama (default: http://localhost:11434)\n  \
            - lmstudio: LM Studio local server\n  \
            - openrouter: OpenRouter API (requires API key)\n\n\
            Configure endpoints in ~/.config/cortex/config.toml"
)]
oss: bool,
```

#### PR 52 - Search capabilities

```rust
#[arg(
    long,
    help = "Enable web search capabilities.\n\n\
            The agent can search the web for:\n  \
            - Documentation and API references\n  \
            - Stack Overflow solutions\n  \
            - GitHub issues and discussions\n  \
            - General programming knowledge\n\n\
            Requires network access."
)]
search: bool,
```

#### PR 48 & 47 - Scrape command examples

```rust
// cortex-cli/src/commands/scrape.rs
#[arg(
    long,
    value_name = "SELECTOR",
    help = "CSS selector to extract specific elements.\n\n\
            Examples:\n  \
            - 'article': Select all <article> elements\n  \
            - '.content': Select elements with class 'content'\n  \
            - '#main': Select element with id 'main'\n  \
            - 'div.post > p': Select <p> children of <div class='post'>\n  \
            - '[data-testid=\"code\"]': Select by data attribute"
)]
selector: Option<String>,

#[arg(
    long,
    value_name = "USER_AGENT",
    help = "Custom User-Agent header for the request.\n\n\
            Common user agents:\n  \
            - 'Mozilla/5.0 (compatible; Googlebot/2.1)': Googlebot\n  \
            - 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36': Chrome/Windows\n  \
            - 'curl/7.88.1': curl default"
)]
user_agent: Option<String>,
```

### 2. Validation Improvements (Group B)

#### PR 45 - Exit code on JSON parse failure

```rust
// cortex-cli/src/commands/import.rs

pub async fn execute(cmd: ImportCommand) -> Result<ExitCode> {
    match load_and_parse(&cmd.file).await {
        Ok(data) => {
            process_import(data).await?;
            Ok(ExitCode::SUCCESS)
        }
        Err(e) => {
            eprintln!("Error: Failed to parse import file: {}", e);
            eprintln!("Hint: Ensure the file is valid JSON/YAML");
            Ok(ExitCode::FAILURE)  // Exit code 1
        }
    }
}
```

#### PR 29 - User-friendly host validation

```rust
// cortex-cli/src/commands/serve.rs

fn validate_host(host: &str) -> Result<(), String> {
    // Check for common mistakes
    if host.starts_with("http://") || host.starts_with("https://") {
        return Err(format!(
            "Invalid host '{}': Do not include the protocol.\n\
             Use '{}' instead.",
            host,
            host.trim_start_matches("http://").trim_start_matches("https://")
        ));
    }
    
    // Validate format
    if !host.parse::<std::net::IpAddr>().is_ok() && !is_valid_hostname(host) {
        return Err(format!(
            "Invalid host '{}': Must be a valid IP address or hostname.\n\
             Examples: '127.0.0.1', 'localhost', '0.0.0.0'",
            host
        ));
    }
    
    Ok(())
}

fn is_valid_hostname(s: &str) -> bool {
    !s.is_empty() 
        && s.len() <= 253
        && s.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '.')
        && !s.starts_with('-')
        && !s.ends_with('-')
}
```

#### PR 27 - Session ID format errors

```rust
// cortex-cli/src/commands/run.rs

fn parse_session_id(id: &str) -> Result<SessionId, SessionError> {
    // UUID format
    if let Ok(uuid) = uuid::Uuid::parse_str(id) {
        return Ok(SessionId::Uuid(uuid));
    }
    
    // Short ID format (8 chars hex)
    if id.len() == 8 && id.chars().all(|c| c.is_ascii_hexdigit()) {
        return Ok(SessionId::Short(id.to_string()));
    }
    
    // Invalid
    Err(SessionError::InvalidFormat {
        provided: id.to_string(),
        hint: "Session ID must be:\n  \
               - A full UUID (e.g., '550e8400-e29b-41d4-a716-446655440000')\n  \
               - A short ID (8 hex characters, e.g., '550e8400')\n\n\
               Use 'cortex sessions' to list available sessions.".to_string(),
    })
}
```

### 3. Feature Improvements (Group C)

#### PR 50 - Logout confirmation

```rust
// cortex-cli/src/commands/login.rs

pub async fn logout(force: bool) -> Result<()> {
    if !force {
        println!("You are about to log out from Cortex.");
        println!("This will remove your stored credentials.");
        print!("\nAre you sure? [y/N] ");
        std::io::stdout().flush()?;
        
        let mut input = String::new();
        std::io::stdin().read_line(&mut input)?;
        
        if !input.trim().eq_ignore_ascii_case("y") {
            println!("Logout cancelled.");
            return Ok(());
        }
    }
    
    // Proceed with logout
    keyring::delete_credentials()?;
    println!("✓ Logged out successfully.");
    
    Ok(())
}
```

#### PR 41 - Environment variables documentation

Ajouter une section dans l'aide:

```rust
// cortex-cli/src/main.rs

const AFTER_HELP: &str = "\
ENVIRONMENT VARIABLES:
    CORTEX_HOME          Override config directory (default: ~/.config/cortex)
    CORTEX_API_KEY       API key (alternative to --with-api-key)
    CORTEX_MODEL         Default model (alternative to --model)
    CORTEX_DEBUG         Enable debug logging (set to '1' or 'true')
    NO_COLOR             Disable colored output
    VISUAL               Editor for /edit command (fallback: EDITOR)
    EDITOR               Fallback editor

CONFIGURATION:
    Config file: ~/.config/cortex/config.toml
    Sessions:    ~/.local/share/cortex/sessions/
    Logs:        ~/.cache/cortex/logs/
";

#[derive(Parser)]
#[command(
    name = "cortex",
    about = "AI-powered coding assistant",
    after_help = AFTER_HELP
)]
struct Cli {
    // ...
}
```

#### PR 30 - Alternative workflow for built-in agents

```rust
// cortex-cli/src/commands/agent.rs

pub async fn remove(name: &str) -> Result<()> {
    let registry = AgentRegistry::new();
    
    if registry.is_builtin(name) {
        println!("Cannot remove built-in agent '{}'.", name);
        println!("\nAlternatives:");
        println!("  • Create a custom agent to override: cortex agent create --name {}", name);
        println!("  • Disable the agent in config: agents.disabled = [\"{}\"]", name);
        println!("  • Use a different agent: cortex --agent <other-agent>");
        
        return Err(anyhow!("Cannot remove built-in agent"));
    }
    
    // Proceed with removal
    registry.remove(name)?;
    println!("✓ Agent '{}' removed.", name);
    
    Ok(())
}
```

### 4. Safety Improvements (Group H)

#### PR 6 - Prevent reading special device files

```rust
// Créer cortex-utils/src/file_safety.rs

use std::path::Path;
use std::os::unix::fs::FileTypeExt;

const MAX_FILE_SIZE: u64 = 100 * 1024 * 1024; // 100MB

pub fn validate_file_for_read(path: &Path) -> Result<(), FileError> {
    let metadata = std::fs::metadata(path)?;
    
    // Check file type
    let file_type = metadata.file_type();
    
    #[cfg(unix)]
    {
        if file_type.is_block_device() {
            return Err(FileError::BlockDevice(path.to_path_buf()));
        }
        if file_type.is_char_device() {
            return Err(FileError::CharDevice(path.to_path_buf()));
        }
        if file_type.is_fifo() {
            return Err(FileError::Fifo(path.to_path_buf()));
        }
        if file_type.is_socket() {
            return Err(FileError::Socket(path.to_path_buf()));
        }
    }
    
    // Check for special paths
    let path_str = path.to_string_lossy();
    if path_str.starts_with("/dev/") 
        || path_str.starts_with("/proc/")
        || path_str.starts_with("/sys/")
    {
        return Err(FileError::SpecialPath(path.to_path_buf()));
    }
    
    // Check file size
    if metadata.len() > MAX_FILE_SIZE {
        return Err(FileError::TooLarge {
            path: path.to_path_buf(),
            size: metadata.len(),
            max: MAX_FILE_SIZE,
        });
    }
    
    Ok(())
}

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("Cannot read block device: {0}")]
    BlockDevice(PathBuf),
    #[error("Cannot read character device: {0}")]
    CharDevice(PathBuf),
    #[error("Cannot read FIFO: {0}")]
    Fifo(PathBuf),
    #[error("Cannot read socket: {0}")]
    Socket(PathBuf),
    #[error("Cannot read special path: {0}")]
    SpecialPath(PathBuf),
    #[error("File too large: {path} ({size} bytes, max {max})")]
    TooLarge { path: PathBuf, size: u64, max: u64 },
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
```

## Fichiers à Créer

```
cortex-utils/src/
└── file_safety.rs
```

## Fichiers à Modifier

1. `cortex-cli/src/main.rs` - Help texts et AFTER_HELP
2. `cortex-cli/src/commands/pr.rs` - --force warning
3. `cortex-cli/src/commands/scrape.rs` - Examples
4. `cortex-cli/src/commands/import.rs` - Exit codes
5. `cortex-cli/src/commands/serve.rs` - Host validation
6. `cortex-cli/src/commands/run.rs` - Session ID errors
7. `cortex-cli/src/commands/login.rs` - Logout confirmation
8. `cortex-cli/src/commands/agent.rs` - Builtin warning

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    #[test]
    fn test_host_validation() {
        assert!(validate_host("127.0.0.1").is_ok());
        assert!(validate_host("localhost").is_ok());
        assert!(validate_host("0.0.0.0").is_ok());
        
        assert!(validate_host("http://localhost").is_err());
        assert!(validate_host("not a host!").is_err());
    }
    
    #[test]
    fn test_session_id_parsing() {
        // Valid UUID
        assert!(parse_session_id("550e8400-e29b-41d4-a716-446655440000").is_ok());
        
        // Valid short ID
        assert!(parse_session_id("550e8400").is_ok());
        
        // Invalid
        assert!(parse_session_id("invalid").is_err());
        assert!(parse_session_id("12345").is_err());
    }
    
    #[test]
    fn test_file_safety_validation() {
        // Regular file should be OK
        let temp = tempfile::NamedTempFile::new().unwrap();
        assert!(validate_file_for_read(temp.path()).is_ok());
        
        // Special paths should fail
        #[cfg(unix)]
        {
            assert!(validate_file_for_read(Path::new("/dev/null")).is_err());
            assert!(validate_file_for_read(Path::new("/proc/self/status")).is_err());
        }
    }
}
```

## Sécurité

1. **Pas de lecture de devices** - Bloquer /dev/, /proc/, /sys/
2. **Limite de taille** - Éviter les attaques par fichiers géants
3. **Validation des entrées** - Tous les inputs CLI validés
4. **Pas de secrets en help** - Ne pas inclure d'exemples avec de vraies clés

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Mettre de vraies API keys dans les exemples
2. ❌ Ignorer les erreurs de validation
3. ❌ Permettre la lecture de fichiers arbitraires
4. ❌ Help text trop long (garder concis)
5. ❌ Casser la compatibilité des flags existants

## Critères de Succès

- [ ] Tous les help texts améliorés
- [ ] Validations robustes avec messages clairs
- [ ] Exit codes corrects
- [ ] Confirmation pour logout
- [ ] Alternative pour built-in agents
- [ ] Tests passent

## Estimation

| Tâche | Durée |
|-------|-------|
| Help text improvements (11 items) | 1 jour |
| Validation improvements (4 items) | 0.5 jour |
| Feature improvements (3 items) | 0.5 jour |
| Safety improvements (1 item) | 0.5 jour |
| Tests | 0.5 jour |
| **Total** | **3 jours** |

---

*Agent autonome - Pas de dépendance externe*
