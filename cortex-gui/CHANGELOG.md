# Changelog

All notable changes to the Cortex GUI will be documented in this file.

## [0.1.0] - 2026-01-21

### Added

- Initial release of Cortex GUI
- Full feature parity with Conductor CLI (~100%)

#### Core Features

- Session management (create, list, fork, resume, delete)
- Message handling with streaming responses
- Tool approval system (approve, deny, abort)
- Context management (undo, redo, compact)

#### Git Integration

- Real git status with porcelain parsing
- Checkpoints (list, create, restore)
- Push, stage, unstage operations
- Commit creation

#### Plan Mode

- Interactive Q&A before implementation
- Plan state management
- Execute plan functionality

#### File Mentions

- Fuzzy file search with @-trigger
- Git ls-files integration
- Autocomplete UI

#### Chat Search

- Cmd+F search in chat history
- Cmd+G navigation between results
- Highlighting matches

#### GitHub Integration

- List repos, PRs, issues
- Create, update, merge PRs
- View CI check status

#### Todos System

- localStorage persistence
- Merge blocking when incomplete
- CRUD operations

#### Keyboard Shortcuts

- 19 Conductor-compatible shortcuts
- Cmd+/ shortcuts help dialog
- Global and contextual shortcuts

#### Terminal Backend

- Sync command execution
- Streaming output support
- Platform-specific shell detection

#### Notes/Scratchpad

- Per-session notes with @notes tag
- Auto-save with debounce
- localStorage persistence

#### Enhanced Diff Viewer

- Mark files as viewed
- File list navigation
- Side-by-side mode toggle

#### Thinking Mode

- Claude (on/off) toggle
- Codex levels (off/low/medium/high/xhigh)

#### Attachments

- Image, PDF, text file support
- Drag & drop, paste support
- Preview with thumbnails

#### Run Panel

- Unique port per session
- Streaming output
- Start/stop controls

### Technical

- Tauri 2.x with SolidJS frontend
- 52 Tauri commands
- 15 SolidJS stores
- 130+ TypeScript files
- 20 Rust backend files
