# Fabric Zed Extension

A Zed editor extension that integrates with the Fabric CLI for AI-powered coding assistance.

## Features

### Slash Commands

The extension provides several slash commands for interacting with Fabric AI directly from the Zed editor:

| Command | Description | Example |
|---------|-------------|---------|
| `/fabric` | Send a message to Fabric AI | `/fabric @gpt-4 explain this function` |
| `/ask` | Ask a question about your code | `/ask How do I implement authentication?` |
| `/explain` | Get an explanation of selected code | `/explain detailed` |
| `/review` | Request a code review | `/review security` |
| `/refactor` | Get refactoring suggestions | `/refactor simplify` |
| `/test` | Generate tests for selected code | `/test unit` |
| `/doc` | Generate documentation | `/doc api` |

### Model Selection

You can specify which AI model to use by prefixing your message with `@model-name`:

```
/fabric @claude-3-opus Implement a binary search tree
/ask @gpt-4-turbo What's the time complexity of this algorithm?
```

Supported models:
- `gpt-4` - GPT-4 (Most capable)
- `gpt-4-turbo` - GPT-4 Turbo (Faster)
- `gpt-3.5-turbo` - GPT-3.5 Turbo (Fast & cheap)
- `claude-3-opus` - Claude 3 Opus (Most capable)
- `claude-3-sonnet` - Claude 3 Sonnet (Balanced)
- `claude-3-haiku` - Claude 3 Haiku (Fastest)

### Context Server

The Fabric Context Server provides code context to the AI assistant using the Model Context Protocol (MCP):

- **File indexing** - Indexes your project files for semantic search
- **Symbol resolution** - Understands code symbols and their relationships
- **Git integration** - Provides git history and change context
- **Embedding search** - Semantic code search using embeddings

### Language Server

The Fabric LSP provides:

- **AI-powered completions** - Intelligent code completions powered by AI
- **Inline suggestions** - Ghost text suggestions as you type
- **Code actions** - Quick fixes and refactoring suggestions
- **Diagnostics** - AI-powered code analysis and suggestions

## Installation

### From Zed Extension Gallery

1. Open Zed
2. Press `Cmd+Shift+P` (Mac) or `Ctrl+Shift+P` (Linux/Windows)
3. Search for "Install Extension"
4. Search for "Fabric"
5. Click Install

### From Source

1. Clone this repository
2. Build the extension:
   ```bash
   cd cli/sdks/zed
   cargo build --release --target wasm32-wasip1
   ```
3. Copy the built extension to your Zed extensions directory

## Configuration

### Extension Settings

Add to your Zed settings (`~/.config/zed/settings.json`):

```json
{
  "lsp": {
    "fabric-lsp": {
      "initialization_options": {
        "fabric": {
          "apiEndpoint": "http://localhost:3000",
          "defaultModel": "gpt-4",
          "features": {
            "completions": true,
            "inlineHints": true,
            "codeActions": true
          }
        }
      }
    }
  }
}
```

### Environment Variables

The extension respects the following environment variables:

| Variable | Description | Default |
|----------|-------------|---------|
| `FABRIC_API_ENDPOINT` | Fabric API endpoint | `http://localhost:3000` |
| `FABRIC_AUTH_TOKEN` | Authentication token | - |
| `FABRIC_DEFAULT_MODEL` | Default AI model | `gpt-4` |

## Development

### Prerequisites

- Rust 1.75 or later
- wasm32-wasip1 target (`rustup target add wasm32-wasip1`)
- Zed editor for testing

### Building

```bash
# Build for WASM
cargo build --release --target wasm32-wasip1

# Run tests
cargo test
```

### Project Structure

```
cli/sdks/zed/
├── extension.toml      # Extension manifest
├── Cargo.toml          # Rust dependencies
├── src/
│   ├── lib.rs          # Main extension entry point
│   ├── fabric_lsp.rs   # LSP integration
│   ├── slash_commands.rs # Slash command handlers
│   └── context.rs      # Context server implementation
└── README.md           # This file
```

### Testing Locally

1. Build the extension
2. Create a symbolic link from your Zed extensions directory to the built extension:
   ```bash
   ln -s /path/to/cli/sdks/zed ~/.config/zed/extensions/fabric
   ```
3. Restart Zed
4. The extension should be available

## API Reference

### Slash Command API

The extension uses Zed's slash command API:

```rust
fn complete_slash_command_argument(
    &self,
    command: SlashCommand,
    args: Vec<String>,
) -> Result<Vec<SlashCommandArgumentCompletion>, String>

fn run_slash_command(
    &self,
    command: SlashCommand,
    args: Vec<String>,
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String>
```

### Context Server API

The context server implements the Model Context Protocol (MCP):

- **Resources**: File contents, symbols, git info
- **Tools**: Code search, symbol lookup, diagnostics
- **Prompts**: Code explanation, review, test generation

### Fabric HTTP API

The extension communicates with Fabric's HTTP API:

```
POST /api/chat
{
  "model": "gpt-4",
  "messages": [
    {"role": "user", "content": "..."}
  ],
  "stream": false
}
```

## Troubleshooting

### Extension Not Loading

1. Check that Fabric CLI is installed and in PATH
2. Verify the extension is built for the correct target
3. Check Zed's extension logs

### API Connection Issues

1. Verify the Fabric backend is running
2. Check the API endpoint configuration
3. Verify authentication token if required

### LSP Not Working

1. Check language server logs in Zed
2. Verify the Fabric binary supports the `lsp` command
3. Check initialization options in settings

## Contributing

Contributions are welcome! Please see the main repository's contributing guidelines.

## License

Apache-2.0
