# Sandboxing: GAPS CRITIQUES

## ⚠️ ALERTE: Windows Sandbox Incomplet

**Situation actuelle Cortex**: Le sandbox Windows est un **STUB** - il ne fournit PAS d'isolation reelle!

## Comparaison par Plateforme

### Linux (Landlock + seccomp) ✅ OK
| Feature | Cortex | Codex | Status |
|---------|--------|-------|--------|
| Landlock V5 | ✅ | ✅ | Parite |
| seccomp network filter | ✅ | ✅ | Parite |
| AF_UNIX exception | ✅ | ✅ | Parite |
| PR_SET_NO_NEW_PRIVS | ✅ | ✅ | Parite |

### macOS (Seatbelt) ⚠️ Partiel
| Feature | Cortex | Codex | Gap |
|---------|--------|-------|-----|
| sandbox-exec | ✅ | ✅ | OK |
| Dynamic SBPL | ✅ | ✅ | OK |
| `.git`/`.codex` read-only | ❌ | ✅ | **MANQUANT** |
| Path canonicalization | ❌ | ✅ | **MANQUANT** |
| Git worktree detection | ❌ | ✅ | **MANQUANT** |

### Windows ❌ CRITIQUE
| Feature | Cortex | Codex | Gap |
|---------|--------|-------|-----|
| Job Objects | ✅ | ⚠️ | OK |
| Restricted Tokens | ✅ | ✅ | OK |
| **CreateProcessAsUserW** | ❌ | ✅ | **CRITIQUE** |
| **ACL-based file restriction** | ❌ | ✅ | **CRITIQUE** |
| **Capability SIDs** | ❌ | ✅ | **CRITIQUE** |
| **World-writable audit** | ❌ | ✅ | **CRITIQUE** |
| **Network blocking env vars** | ❌ | ✅ | **CRITIQUE** |
| **Logon SID extraction** | ❌ | ✅ | **MANQUANT** |
| **Default DACL for IPC** | ❌ | ✅ | **MANQUANT** |
| **User profile hiding** | ❌ | ✅ | **MANQUANT** |

## Fonctionnalites Windows a Implementer

### 1. ACL-based File Restriction
```rust
// Porter de codex-rs/windows-sandbox-rs/src/acl.rs
pub unsafe fn add_allow_ace(path: &Path, psid: *mut c_void) -> Result<bool> {
    let explicit = EXPLICIT_ACCESS_W {
        grfAccessPermissions: FILE_GENERIC_READ | FILE_GENERIC_WRITE | FILE_GENERIC_EXECUTE,
        grfAccessMode: SET_ACCESS,
        grfInheritance: CONTAINER_INHERIT_ACE | OBJECT_INHERIT_ACE,
        Trustee: TRUSTEE_W { TrusteeForm: TRUSTEE_IS_SID, ptstrName: psid },
    };
    SetEntriesInAclW(...);
    SetNamedSecurityInfoW(...);
}

pub unsafe fn add_deny_write_ace(path: &Path, psid: *mut c_void) -> Result<bool> {
    // Pour bloquer .git, world-writable directories
}
```

### 2. Network Blocking via Environment
```rust
// Porter de codex-rs/windows-sandbox-rs/src/env.rs
pub fn apply_no_network_to_env(env_map: &mut HashMap<String, String>) -> Result<()> {
    env_map.insert("HTTP_PROXY".into(), "http://127.0.0.1:9".into());
    env_map.insert("HTTPS_PROXY".into(), "http://127.0.0.1:9".into());
    env_map.insert("ALL_PROXY".into(), "http://127.0.0.1:9".into());
    env_map.insert("PIP_NO_INDEX".into(), "1".into());
    env_map.insert("NPM_CONFIG_OFFLINE".into(), "true".into());
    env_map.insert("CARGO_NET_OFFLINE".into(), "true".into());
    env_map.insert("GIT_SSH_COMMAND".into(), "cmd /c exit 1".into());
    env_map.insert("GIT_ALLOW_PROTOCOLS".into(), "".into());
    
    // Creer stubs ssh.bat, scp.bat
    ensure_denybin(&["ssh", "scp"], ...);
}
```

### 3. World-Writable Audit
```rust
// Porter de codex-rs/windows-sandbox-rs/src/audit.rs
pub fn audit_everyone_writable(cwd: &Path, env: &HashMap<String, String>) -> Result<Vec<PathBuf>> {
    // Scanne: CWD, TEMP, TMP, USERPROFILE, PUBLIC, PATH entries, C:/, C:/Windows
    // Limite: 2 secondes, 50000 items max
    // Retourne les chemins avec Everyone:Write
}

pub fn apply_capability_denies_for_world_writable(paths: &[PathBuf], sid: &CapSid) -> Result<()> {
    // Applique des Deny ACEs pour bloquer l'ecriture
}
```

### 4. Capability SIDs
```rust
// Porter de codex-rs/windows-sandbox-rs/src/cap.rs
pub fn load_or_create_cap_sids(codex_home: &Path) -> Result<CapSids> {
    // Deux SIDs distincts pour isoler read-only vs workspace-write
    CapSids {
        readonly: "S-1-15-3-...",
        workspace: "S-1-15-3-...",
    }
}
```

## Fichiers a Porter depuis Codex

| Fichier Source | Destination |
|---------------|-------------|
| `codex-rs/windows-sandbox-rs/src/acl.rs` | `cortex-windows-sandbox/src/acl.rs` |
| `codex-rs/windows-sandbox-rs/src/audit.rs` | `cortex-windows-sandbox/src/audit.rs` |
| `codex-rs/windows-sandbox-rs/src/env.rs` | `cortex-windows-sandbox/src/env.rs` |
| `codex-rs/windows-sandbox-rs/src/cap.rs` | `cortex-windows-sandbox/src/cap.rs` |
| `codex-rs/windows-sandbox-rs/src/allow.rs` | `cortex-windows-sandbox/src/allow.rs` |

## Ameliorations macOS

### Protection .git/.cortex read-only
```lisp
; Ajouter dans la politique Seatbelt
(allow file-write*
  (require-all
    (subpath (param "WRITABLE_ROOT_0"))
    (require-not (subpath (param "WRITABLE_ROOT_0_RO_0")))  ; .git
    (require-not (subpath (param "WRITABLE_ROOT_0_RO_1")))  ; .cortex
  )
)
```

## Priorite d'Implementation

| Tache | Priorite | Impact Securite |
|-------|----------|-----------------|
| Windows ACL | **CRITIQUE** | Isolation fichiers |
| Windows env vars | **CRITIQUE** | Blocage reseau |
| Windows audit | **HAUTE** | Detection vulnerabilites |
| macOS .git protection | **HAUTE** | Protection code |
| Windows capability SIDs | **HAUTE** | Separation privileges |
