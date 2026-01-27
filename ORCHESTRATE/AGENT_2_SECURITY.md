# AGENT_2: Network Proxy & Sécurité Sandbox

## Mission

Implémenter un système de proxy réseau avancé avec protection SSRF complète et améliorer la sécurité du sandbox existant, inspiré d'OpenAI Codex.

## Contexte

**Source de référence:** AMELIORATIONS.md Sections 4, 16.4.1, 16.4.3  
**RECOMMANDATIONS.MD:** Section 4 (Network Proxy Avancé)  
**Priorité:** 🔴 Critique  
**Effort estimé:** 5-7 jours développeur  
**Dépendances internes:** cortex-sandbox/ (existant), cortex-network-proxy/ (existant mais basique)

## État Actuel dans cortex-cli

### Sandbox (cortex-sandbox/)
- ✅ Linux Landlock sandbox
- ✅ macOS Seatbelt sandbox
- ✅ Windows restricted token
- ❌ Modes avancés (read-only, workspace-write, danger-full-access)
- ❌ Protection SSRF complète

### Network Proxy (cortex-network-proxy/)
- Existe mais nécessite vérification de l'implémentation
- Manque protection DNS rebinding
- Manque patterns de domaines avancés

## Objectifs Spécifiques

### 1. Protection SSRF Complète

Créer `cortex-network-proxy/src/ssrf.rs`:

```rust
//! Protection SSRF complète selon les RFCs

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Vérifie si une IP est non-publique (bloquée par défaut)
pub fn is_non_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => is_non_public_ipv4(ip),
        IpAddr::V6(ip) => is_non_public_ipv6(ip),
    }
}

fn is_non_public_ipv4(ip: Ipv4Addr) -> bool {
    ip.is_loopback()                           // 127.0.0.0/8
        || ip.is_private()                      // 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16
        || ip.is_link_local()                   // 169.254.0.0/16
        || ip.is_unspecified()                  // 0.0.0.0
        || ip.is_multicast()                    // 224.0.0.0/4
        || ip.is_broadcast()                    // 255.255.255.255
        || ipv4_in_cidr(ip, [0, 0, 0, 0], 8)    // "this network" (RFC 1122)
        || ipv4_in_cidr(ip, [100, 64, 0, 0], 10)  // CGNAT (RFC 6598)
        || ipv4_in_cidr(ip, [192, 0, 0, 0], 24)   // IETF Protocol (RFC 6890)
        || ipv4_in_cidr(ip, [192, 0, 2, 0], 24)   // TEST-NET-1 (RFC 5737)
        || ipv4_in_cidr(ip, [198, 18, 0, 0], 15)  // Benchmarking (RFC 2544)
        || ipv4_in_cidr(ip, [198, 51, 100, 0], 24) // TEST-NET-2 (RFC 5737)
        || ipv4_in_cidr(ip, [203, 0, 113, 0], 24)  // TEST-NET-3 (RFC 5737)
        || ipv4_in_cidr(ip, [240, 0, 0, 0], 4)     // Reserved (RFC 6890)
}

fn is_non_public_ipv6(ip: Ipv6Addr) -> bool {
    // Handle IPv4-mapped addresses
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_non_public_ipv4(v4);
    }
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        // fc00::/7 - Unique local (RFC 4193)
        || (ip.segments()[0] & 0xfe00) == 0xfc00
        // fe80::/10 - Link local
        || (ip.segments()[0] & 0xffc0) == 0xfe80
}
```

### 2. Domain Pattern Matching

```rust
// cortex-network-proxy/src/policy.rs

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

/// Pattern de domaine pour contrôle d'accès
pub enum DomainPattern {
    /// "*" - Tout autoriser
    Any,
    /// "**.example.com" - Apex + sous-domaines
    ApexAndSubdomains(String),
    /// "*.example.com" - Sous-domaines uniquement
    SubdomainsOnly(String),
    /// "example.com" - Match exact
    Exact(String),
}

impl DomainPattern {
    pub fn parse(pattern: &str) -> Self {
        if pattern == "*" {
            DomainPattern::Any
        } else if pattern.starts_with("**.") {
            DomainPattern::ApexAndSubdomains(pattern[3..].to_lowercase())
        } else if pattern.starts_with("*.") {
            DomainPattern::SubdomainsOnly(pattern[2..].to_lowercase())
        } else {
            DomainPattern::Exact(pattern.to_lowercase())
        }
    }
    
    pub fn matches(&self, host: &str) -> bool {
        let host = host.to_lowercase();
        match self {
            DomainPattern::Any => true,
            DomainPattern::Exact(domain) => host == *domain,
            DomainPattern::SubdomainsOnly(domain) => {
                host.ends_with(&format!(".{}", domain)) && host != *domain
            }
            DomainPattern::ApexAndSubdomains(domain) => {
                host == *domain || host.ends_with(&format!(".{}", domain))
            }
        }
    }
}
```

### 3. DNS Rebinding Protection

```rust
// cortex-network-proxy/src/dns.rs

use tokio::net::lookup_host;

/// Vérifie si un hostname résout vers une IP non-publique
/// Protection contre DNS rebinding attacks
pub async fn host_resolves_to_non_public(host: &str, port: u16) -> bool {
    let addr = format!("{}:{}", host, port);
    match lookup_host(&addr).await {
        Ok(addrs) => {
            for addr in addrs {
                if is_non_public_ip(addr.ip()) {
                    return true;
                }
            }
            false
        }
        Err(_) => false, // DNS failure = block for safety
    }
}

/// Double-check DNS resolution pour éviter les attaques time-of-check
pub async fn safe_connect(host: &str, port: u16) -> Result<TcpStream, ProxyError> {
    // Premier check
    if host_resolves_to_non_public(host, port).await {
        return Err(ProxyError::NonPublicIp);
    }
    
    // Connect
    let stream = TcpStream::connect((host, port)).await?;
    
    // Vérifier l'IP réelle de la connexion
    if is_non_public_ip(stream.peer_addr()?.ip()) {
        stream.shutdown(Shutdown::Both)?;
        return Err(ProxyError::NonPublicIp);
    }
    
    Ok(stream)
}
```

### 4. Network Modes Configuration

```rust
// cortex-network-proxy/src/config.rs

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkMode {
    /// Tout le trafic HTTP autorisé
    Full,
    /// Seulement GET, HEAD, OPTIONS
    Limited,
    /// Pas de réseau
    Disabled,
}

impl NetworkMode {
    pub fn allows_method(&self, method: &str) -> bool {
        match self {
            NetworkMode::Full => true,
            NetworkMode::Limited => {
                matches!(method.to_uppercase().as_str(), "GET" | "HEAD" | "OPTIONS")
            }
            NetworkMode::Disabled => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkProxyConfig {
    pub enabled: bool,
    pub mode: NetworkMode,
    pub allowed_domains: Vec<String>,
    pub denied_domains: Vec<String>,
    pub allow_local_binding: bool,
    pub allow_unix_sockets: Vec<String>,
}

impl Default for NetworkProxyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: NetworkMode::Limited,
            allowed_domains: vec![],
            denied_domains: vec![],
            allow_local_binding: false, // Sécurité par défaut
            allow_unix_sockets: vec![],
        }
    }
}
```

### 5. Sandbox Modes Avancés

Étendre `cortex-sandbox/src/lib.rs`:

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SandboxMode {
    /// Lecture seule, pas d'écriture
    ReadOnly,
    /// Écriture dans le workspace courant et /tmp uniquement
    WorkspaceWrite,
    /// ⚠️ Accès complet - DANGEREUX
    DangerFullAccess,
}

impl SandboxMode {
    pub fn writable_paths(&self, workspace: &Path) -> Vec<PathBuf> {
        match self {
            SandboxMode::ReadOnly => vec![],
            SandboxMode::WorkspaceWrite => {
                vec![
                    workspace.to_path_buf(),
                    PathBuf::from("/tmp"),
                    dirs::cache_dir().unwrap_or_default(),
                ]
            }
            SandboxMode::DangerFullAccess => vec![PathBuf::from("/")],
        }
    }
    
    pub fn allows_network(&self) -> bool {
        !matches!(self, SandboxMode::ReadOnly)
    }
}
```

### 6. CVE-2025-59532 Protection

Patch de sécurité critique (référence Codex):

```rust
// cortex-sandbox/src/boundary.rs

/// Valide que le chemin est dans les limites autorisées
/// Protège contre CVE-2025-59532 (sandbox bypass via cwd manipulation)
pub fn validate_path_in_boundary(
    path: &Path,
    user_start_dir: &Path,
    allowed_roots: &[PathBuf],
) -> Result<(), SandboxError> {
    // CRITIQUE: La boundary est basée sur le répertoire de démarrage USER
    // PAS sur le cwd qui peut être manipulé par le modèle
    
    let canonical = path.canonicalize()?;
    
    // Vérifier contre le répertoire de démarrage de l'utilisateur
    if canonical.starts_with(user_start_dir) {
        return Ok(());
    }
    
    // Vérifier contre les roots explicitement autorisés
    for root in allowed_roots {
        if canonical.starts_with(root) {
            return Ok(());
        }
    }
    
    Err(SandboxError::PathOutsideBoundary(canonical))
}
```

## Fichiers à Créer

```
cortex-network-proxy/src/
├── ssrf.rs           # Protection SSRF complète
├── dns.rs            # DNS rebinding protection
├── policy.rs         # Domain patterns
├── boundary.rs       # Path boundary validation

cortex-sandbox/src/
├── modes.rs          # Sandbox modes avancés
├── boundary.rs       # Path validation
```

## Fichiers à Modifier

1. `cortex-network-proxy/src/lib.rs` - Exports nouveaux modules
2. `cortex-network-proxy/src/config.rs` - Étendre configuration
3. `cortex-sandbox/src/lib.rs` - Ajouter modes et boundary
4. `cortex-sandbox/src/landlock.rs` - Intégrer modes
5. `cortex-sandbox/src/seatbelt.rs` - Intégrer modes

## Tests Requis

```rust
#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_ssrf_protection_loopback() {
        assert!(is_non_public_ip("127.0.0.1".parse().unwrap()));
        assert!(is_non_public_ip("::1".parse().unwrap()));
    }
    
    #[test]
    fn test_ssrf_protection_private() {
        assert!(is_non_public_ip("10.0.0.1".parse().unwrap()));
        assert!(is_non_public_ip("192.168.1.1".parse().unwrap()));
        assert!(is_non_public_ip("172.16.0.1".parse().unwrap()));
    }
    
    #[test]
    fn test_ssrf_protection_cgnat() {
        assert!(is_non_public_ip("100.64.0.1".parse().unwrap()));
    }
    
    #[test]
    fn test_public_ip_allowed() {
        assert!(!is_non_public_ip("8.8.8.8".parse().unwrap()));
        assert!(!is_non_public_ip("1.1.1.1".parse().unwrap()));
    }
    
    #[test]
    fn test_domain_pattern_exact() {
        let pattern = DomainPattern::parse("example.com");
        assert!(pattern.matches("example.com"));
        assert!(!pattern.matches("sub.example.com"));
    }
    
    #[test]
    fn test_domain_pattern_subdomain() {
        let pattern = DomainPattern::parse("*.example.com");
        assert!(!pattern.matches("example.com"));
        assert!(pattern.matches("sub.example.com"));
    }
    
    #[test]
    fn test_domain_pattern_apex_and_sub() {
        let pattern = DomainPattern::parse("**.example.com");
        assert!(pattern.matches("example.com"));
        assert!(pattern.matches("sub.example.com"));
    }
    
    #[tokio::test]
    async fn test_dns_rebinding_protection() {
        // localhost doit être bloqué même avec DNS
        assert!(host_resolves_to_non_public("localhost", 80).await);
    }
    
    #[test]
    fn test_sandbox_boundary_validation() {
        let user_dir = PathBuf::from("/home/user/project");
        let allowed = vec![PathBuf::from("/tmp")];
        
        // Dans la boundary
        assert!(validate_path_in_boundary(
            Path::new("/home/user/project/src/main.rs"),
            &user_dir,
            &allowed
        ).is_ok());
        
        // Hors boundary
        assert!(validate_path_in_boundary(
            Path::new("/etc/passwd"),
            &user_dir,
            &allowed
        ).is_err());
    }
}
```

## Configuration TOML

Ajouter au fichier de config global:

```toml
[network_proxy]
enabled = true
mode = "limited"  # "full", "limited", "disabled"
allow_local_binding = false

[network_proxy.policy]
allowed_domains = [
    "**.github.com",
    "**.githubusercontent.com",
    "api.openai.com",
    "api.anthropic.com",
]
denied_domains = [
    "*.local",
    "*.internal",
]

[sandbox]
mode = "workspace-write"  # "read-only", "workspace-write", "danger-full-access"
```

## Sécurité

### Vérifications Critiques

1. **SSRF** - Toutes les IPs non-publiques bloquées par défaut
2. **DNS Rebinding** - Double vérification avant et après connexion
3. **Path Traversal** - Validation stricte des chemins
4. **CVE-2025-59532** - Boundary basée sur user_start_dir, pas cwd

### Audit de Sécurité Requis

Avant merge, vérifier:
- [ ] Pas de bypass possible via IPv6-mapped IPv4
- [ ] Pas de bypass via DNS rebinding
- [ ] Tous les CIDRs RFC sont couverts
- [ ] Boundary validation couvre path traversal
- [ ] Pas de race conditions dans safe_connect

## Ce Qu'il Ne Faut PAS Faire

1. ❌ Autoriser les IPs privées par défaut
2. ❌ Faire confiance au DNS sans double-check
3. ❌ Utiliser le cwd pour déterminer les boundaries
4. ❌ Permettre l'override de allow_local_binding sans warning
5. ❌ Ignorer les IPv4-mapped IPv6 addresses

## Critères de Succès

- [ ] Protection SSRF couvre tous les CIDRs RFC
- [ ] DNS rebinding protection fonctionne
- [ ] Domain patterns fonctionnent (*, **.domain, *.domain)
- [ ] Sandbox modes fonctionnent sur Linux/macOS/Windows
- [ ] CVE-2025-59532 protection validée
- [ ] Tests de sécurité passent
- [ ] Pas de régression sur le sandbox existant

## Estimation

| Tâche | Durée |
|-------|-------|
| Protection SSRF complète | 1.5 jours |
| Domain patterns | 1 jour |
| DNS rebinding protection | 1 jour |
| Sandbox modes | 1.5 jours |
| CVE patch et boundary | 1 jour |
| Tests et audit | 1 jour |
| **Total** | **7 jours** |

---

*Agent autonome - Pas de dépendance externe*
