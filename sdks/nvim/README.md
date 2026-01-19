# fabric.nvim

Neovim plugin for Fabric CLI - AI-powered coding assistance directly in your editor.

## Features

- **Interactive Chat** - Full chat interface in a split or floating window
- **Code Actions** - Explain, fix, refactor, and review code with AI
- **Streaming Responses** - Real-time streaming for faster feedback
- **Inline Diff** - Review and accept/reject code changes
- **Telescope Integration** - Model picker, history browser, action menu
- **Customizable** - Keymaps, UI, and behavior fully configurable

## Requirements

- Neovim >= 0.8
- [Fabric CLI](https://github.com/fabric/fabric) running locally
- `curl` for HTTP requests
- (Optional) [telescope.nvim](https://github.com/nvim-telescope/telescope.nvim) for enhanced pickers

## Installation

### [lazy.nvim](https://github.com/folke/lazy.nvim)

```lua
{
  "fabric/fabric.nvim",
  config = function()
    require("fabric").setup({
      api_url = "http://localhost:3000",
      model = "claude-3.5-sonnet",
    })
  end,
}
```

### [packer.nvim](https://github.com/wbthomason/packer.nvim)

```lua
use {
  "fabric/fabric.nvim",
  config = function()
    require("fabric").setup()
  end,
}
```

### Manual

Clone to your Neovim packages directory:

```bash
git clone https://github.com/fabric/fabric.nvim \
  ~/.local/share/nvim/site/pack/plugins/start/fabric.nvim
```

## Configuration

```lua
require("fabric").setup({
  -- Fabric CLI API endpoint
  api_url = "http://localhost:3000",

  -- Default model
  model = "claude-3.5-sonnet",

  -- Request timeout (ms)
  timeout = 60000,

  -- Enable streaming responses
  stream = true,

  -- Keymaps (set to false to disable individual maps)
  keymaps = {
    chat = "<leader>fc",      -- Toggle chat window
    ask = "<leader>fa",       -- Quick ask prompt
    explain = "<leader>fe",   -- Explain selection (visual mode)
    fix = "<leader>fx",       -- Fix selection (visual mode)
    refactor = "<leader>fr",  -- Refactor selection (visual mode)
    review = "<leader>fv",    -- Review current buffer
  },

  -- UI settings
  ui = {
    chat_width = 80,
    chat_height = 0.8,        -- Fraction for floating window
    chat_position = "right",  -- "right", "left", "bottom", "float"
    border = "rounded",

    icons = {
      user = ">",
      assistant = "<",
      thinking = "...",
      error = "!",
    },
  },
})
```

## Commands

| Command | Description |
|---------|-------------|
| `:FabricChat [position]` | Open chat window (float/right/left/bottom) |
| `:FabricAsk [prompt]` | Quick question |
| `:FabricExplain` | Explain selected code |
| `:FabricFix` | Fix selected code with diff view |
| `:FabricRefactor` | Refactor selected code |
| `:FabricReview` | Review current buffer |
| `:FabricModel [model]` | Switch AI model |
| `:FabricHistory` | Browse chat history |
| `:FabricGenerate [prompt]` | Generate code at cursor |
| `:FabricClear` | Clear conversation |
| `:FabricCancel` | Cancel current request |

## Keymaps

### Default Keymaps

**Normal Mode:**
- `<leader>fc` - Toggle chat window
- `<leader>fa` - Quick ask prompt
- `<leader>fv` - Review current buffer

**Visual Mode:**
- `<leader>fe` - Explain selected code
- `<leader>fx` - Fix selected code
- `<leader>fr` - Refactor selected code

### Chat Buffer

- `q` / `<Esc>` - Close chat
- `i` / `<CR>` - New message
- `<C-c>` - Cancel request
- `C` - Clear conversation
- `y` - Copy last response

### Diff View

- `a` / `<CR>` - Accept changes
- `r` - Reject changes
- `q` / `<Esc>` - Close diff

## Telescope Integration

If telescope.nvim is installed:

```lua
-- Via command
:Telescope fabric          -- Action picker
:Telescope fabric models   -- Model selector
:Telescope fabric history  -- Chat history

-- Via Lua
require("fabric.telescope").actions()
require("fabric.telescope").models()
require("fabric.telescope").history()
```

## Statusline

Add Fabric status to your statusline:

```lua
-- lualine.nvim
require("lualine").setup({
  sections = {
    lualine_x = {
      { require("fabric").statusline },
    },
  },
})
```

## API

Access plugin modules programmatically:

```lua
local fabric = require("fabric")

-- Chat
fabric.chat.open()
fabric.chat.send("Hello!")
fabric.chat.get_messages()

-- API
fabric.api.chat(messages, callback)
fabric.api.chat_stream(messages, on_chunk, on_done)
fabric.api.list_models(callback)

-- Commands
fabric.commands.explain()
fabric.commands.fix()
fabric.commands.refactor()
```

## License

MIT
