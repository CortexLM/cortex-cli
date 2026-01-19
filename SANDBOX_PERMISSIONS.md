# Sandbox Permissions Guide - Fabric CLI

## Why Permission Errors?

Fabric CLI uses a multi-layered sandboxing system to secure command execution. Here are the mechanisms at play:

### 1. Landlock (Linux)

Landlock is a Linux kernel security mechanism (5.13+) that restricts file system access.

**How it works:**
```rust
// Only writable_roots are accessible for writing
let writable_roots = sandbox_policy
    .get_writable_roots_with_cwd(cwd)
    .into_iter()
    .map(|root| root.root)
    .collect();

// The rest of the system is read-only
ruleset.add_rules(path_beneath_rules(&["/"], access_ro))?;
ruleset.add_rules(path_beneath_rules(&writable_roots, access_rw))?;
```

**Typical errors:**
- `EPERM: operation not permitted`
- `EROFS: read-only file system`

### 2. Seccomp (Linux)

Seccomp filters system calls at the kernel level to block network connections.

**Blocked syscalls:**
```rust
deny_syscall(libc::SYS_connect);
deny_syscall(libc::SYS_accept);
deny_syscall(libc::SYS_bind);
deny_syscall(libc::SYS_listen);
deny_syscall(libc::SYS_sendto);
deny_syscall(libc::SYS_sendmsg);
// ...
```

**Exception:** AF_UNIX sockets are allowed for inter-process communication.

**Typical errors:**
- `EPERM` on network calls
- Exit code `159` (128 + SIGSYS)

### 3. Seatbelt (macOS)

On macOS, sandboxing uses Seatbelt technology (sandbox-exec).

**Typical errors:**
- `Operation not permitted`
- `Sandbox: denied`

## Sandbox Modes

### `ReadOnly`
- No writing allowed except `/dev/null`
- Network blocked

### `WorkspaceWrite`
- Writing allowed in workspace (cwd + writable_roots)
- Network still blocked

### `DangerFullAccess`
- Everything is allowed
- **Use with caution!**

## Why Tailwind/npm Fails?

### Problem 1: Network Access
```
npm install tailwindcss
```
This command requires:
- `connect()` to download packages
- `socket()` to establish connections

**Solution:** Use mode with network enabled or pre-install dependencies.

### Problem 2: Writing to node_modules
```
EROFS: read-only file system, mkdir '/project/node_modules'
```

**Solution:** Ensure the project folder is in `writable_roots`.

### Problem 3: npm Cache
```
EACCES: permission denied, mkdir '/root/.npm'
```

**Solution:** Add `~/.npm` to writable_roots.

## Recommended Configuration

### For npm/Tailwind projects:

```toml
# config.toml or CLI flags
sandbox_mode = "workspace_write"
additional_writable_roots = [
    "~/.npm",
    "~/.cache/npm",
]

# If network is needed
network_access = true
```

### Via CLI:

```bash
# Workspace mode with write access
fabric exec --sandbox-mode workspace-write "npm install tailwindcss"

# Mode without restrictions (dangerous but functional)
fabric exec --dangerously-bypass-approvals-and-sandbox "npm create vite@latest"
```

## Sandbox Error Detection

The code automatically detects sandbox errors:

```rust
const SANDBOX_DENIED_KEYWORDS: [&str; 7] = [
    "operation not permitted",
    "permission denied",
    "read-only file system",
    "seccomp",
    "sandbox",
    "landlock",
    "failed to write file",
];
```

When a sandbox error is detected, the agent can:
1. Suggest a less restrictive configuration
2. Request permission escalation
3. Propose an alternative (e.g., use an already installed package)

## Best Practices

1. **Always start restrictive** - Use `ReadOnly` or `WorkspaceWrite` by default

2. **Escalate if necessary** - Request confirmation before using `DangerFullAccess`

3. **Pre-configure writable_roots** - Add necessary paths in advance

4. **Understand requirements** - `npm install` = network + write, `npm run build` = generally read-only

## Code Architecture

```
cli/
├── fabric-sandbox/         # Sandbox implementations
│   └── src/
│       ├── landlock.rs    # Linux Landlock
│       ├── seatbelt.rs    # macOS Seatbelt
│       └── windows.rs     # Windows
├── fabric-exec/           # Command execution
│   └── src/
│       └── runner.rs      # Main runner
└── fabric-execpolicy/     # Execution policy
    └── src/
        └── lib.rs         # Allow/Deny/Ask decisions
```

## References

- [Landlock Documentation](https://docs.kernel.org/security/landlock.html)
- [Seccomp BPF](https://www.kernel.org/doc/html/latest/userspace-api/seccomp_filter.html)
- [macOS Seatbelt](https://developer.apple.com/library/archive/documentation/Security/Conceptual/AppSandboxDesignGuide/)
