# Cortex Desktop

A modern desktop GUI for the Cortex AI coding agent, built with Tauri, SolidJS, and TailwindCSS.

## Features

- **Beautiful UI**: Modern, dark-themed interface inspired by leading AI coding tools
- **Real-time Streaming**: Watch AI responses stream in real-time
- **Code Highlighting**: Syntax highlighting for code blocks
- **Diff Viewer**: Visual diff viewer for file changes
- **Approval System**: Review and approve commands/file edits before execution
- **Session Management**: Create, switch, and manage multiple chat sessions
- **Model Selection**: Support for multiple AI providers (Anthropic, OpenAI, etc.)
- **Keyboard Shortcuts**: Efficient keyboard-driven workflow

## Tech Stack

- **Frontend**: SolidJS, TailwindCSS v4
- **Backend**: Tauri v2 (Rust)
- **Styling**: TailwindCSS with custom theme
- **Icons**: Solid Icons (Feather icons)

## Development

### Prerequisites

- Node.js 18+
- Rust 1.75+
- [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/)

### Setup

```bash
# Install dependencies
npm install

# Start development server
npm run tauri:dev

# Build for production
npm run tauri:build
```

### Project Structure

```
desktop/
├── src/                    # Frontend source
│   ├── components/         # UI components
│   ├── context/            # SolidJS contexts
│   ├── hooks/              # Custom hooks
│   ├── pages/              # Page components
│   ├── styles/             # CSS styles
│   └── utils/              # Utility functions
├── src-tauri/              # Tauri backend
│   ├── src/                # Rust source
│   ├── capabilities/       # Permission capabilities
│   └── icons/              # App icons
├── public/                 # Static assets
└── index.html              # HTML entry point
```

## Architecture

The desktop app communicates with the Cortex CLI via a sidecar process:

1. **Tauri Backend** (Rust): Manages the sidecar process, handles IPC commands
2. **Cortex CLI** (Sidecar): Runs as a background server, provides WebSocket API
3. **Frontend** (SolidJS): Connects to the server via WebSocket for real-time communication

```
┌─────────────────────────────────────────────────────────┐
│                    Cortex Desktop                        │
├─────────────────┬───────────────────────────────────────┤
│  SolidJS UI     │         Tauri Backend (Rust)          │
│  ┌───────────┐  │  ┌─────────────────────────────────┐  │
│  │ Components │  │  │     Sidecar Management         │  │
│  │ + Contexts │◄─┼──┤     (spawn/kill cortex-cli)    │  │
│  └─────┬─────┘  │  └─────────────────────────────────┘  │
│        │        │                                       │
│        │ WebSocket                                      │
│        ▼        │                                       │
│  ┌───────────┐  │  ┌─────────────────────────────────┐  │
│  │  SDK      │──┼──┤     cortex-cli (sidecar)        │  │
│  │  Context  │  │  │     HTTP/WS Server              │  │
│  └───────────┘  │  └─────────────────────────────────┘  │
└─────────────────┴───────────────────────────────────────┘
```

## Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+N` | New session |
| `Ctrl+K` | Command palette |
| `Ctrl+B` | Toggle sidebar |
| `Escape` | Cancel/Close |
| `/`      | Focus prompt |
| `Enter`  | Send message |
| `Shift+Enter` | New line |

## License

Apache-2.0
