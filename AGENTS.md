# AGENTS.md

## Project Overview

Cortex is a Rust-based CLI/TUI application for AI-assisted coding. It provides a terminal interface for interacting with AI models and executing various commands.

## Architecture

This is a monorepo with multiple crates:

- `cortex-cli` - Main CLI binary
- `cortex-tui` - Terminal UI implementation
- `cortex-core` - Core functionality
- `cortex-commands` - Custom command system and built-in commands
- `cortex-agents` - Multi-agent collaboration system
- Other supporting crates

## Key Files

- `Cargo.toml` - Workspace manifest
- `cortex-tui/src/commands/` - TUI command system

## Development Guidelines

### Adding New Slash Commands

**IMPORTANT**: When adding new slash commands, you MUST register them in TWO places for them to work properly:

1. **For autocomplete** - Register in `cortex-tui/src/commands/registry.rs`:
   ```rust
   registry.register(CommandDef::new(
       "your-command",           // primary name
       &["alias1", "alias2"],    // aliases
       "Description of command", // description
       "/your-command [args]",   // usage
       CommandCategory::General, // category
       true,                     // has_args
   ));
   ```

2. **For execution** - Add handler in `cortex-tui/src/commands/executor.rs`:
   - In the `dispatch()` match statement, add your command case
   - Implement a `cmd_your_command()` handler function if needed

If you only add a command to `cortex-commands/src/builtin/` without registering it in the TUI, it will NOT appear in autocomplete and cannot be executed!

### Code Style

- Follow Rust formatting guidelines (rustfmt)
- Use `cargo clippy` for linting
- Prefer `Result` and `Option` over panics
- Document public APIs with doc comments

### Testing

- Write unit tests in the same file using `#[cfg(test)]`
- Use `#[test]` attribute for test functions
- Run `cargo test` before committing
- Add tests for new commands in executor.rs

### Git Workflow

- Use conventional commits (feat:, fix:, docs:, refactor:, test:, chore:)
- Create feature branches for new work
- Keep commits focused and atomic

## Common Tasks

### Building

```bash
cargo build
cargo check
```

### Testing

```bash
cargo test
cargo test -p cortex-tui -- commands
```

### Running

```bash
cargo run -p cortex-cli
```

### Format & Lint

```bash
cargo fmt
cargo clippy
```

## Notes for AI Agents

- This is a Rust workspace project
- Focus on type safety, error handling, and performance
- Avoid unwrap() in production code, mutable global state
- When making changes, prefer small, focused modifications
- Always run tests after modifying command-related code
- Ensure new commands are registered in BOTH registry.rs AND executor.rs
