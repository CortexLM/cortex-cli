---@class Fabric
---Fabric CLI Neovim plugin
---@field config FabricConfig Configuration module
---@field api FabricAPI API client module
---@field chat FabricChat Chat module
---@field ui FabricUI UI module
---@field diff FabricDiff Diff module
---@field commands FabricCommands Commands module
---@field keymaps FabricKeymaps Keymaps module
---@field telescope FabricTelescope Telescope integration
local M = {}

local config = require("fabric.config")
local ui = require("fabric.ui")
local commands = require("fabric.commands")
local keymaps = require("fabric.keymaps")
local telescope = require("fabric.telescope")

---@type boolean
local initialized = false

---Setup Fabric plugin
---@param opts? FabricConfig User configuration
function M.setup(opts)
  if initialized then
    return
  end

  -- Initialize configuration
  config.setup(opts)

  -- Setup highlight groups
  ui.setup_highlights()

  -- Setup commands
  commands.setup()

  -- Setup keymaps
  keymaps.setup()

  -- Setup Telescope extension if available
  telescope.setup()

  -- Create autocommands
  M.setup_autocmds()

  initialized = true
end

---Setup autocommands
function M.setup_autocmds()
  local group = vim.api.nvim_create_augroup("Fabric", { clear = true })

  -- Re-apply highlights on colorscheme change
  vim.api.nvim_create_autocmd("ColorScheme", {
    group = group,
    callback = function()
      ui.setup_highlights()
    end,
  })

  -- Filetype settings for fabric buffers
  vim.api.nvim_create_autocmd("FileType", {
    group = group,
    pattern = { "fabric", "fabric-chat" },
    callback = function()
      vim.opt_local.spell = false
      vim.opt_local.wrap = true
      vim.opt_local.linebreak = true
    end,
  })
end

---Get statusline component
---@return string Statusline string
function M.statusline()
  local cfg = config.get()
  local chat = require("fabric.chat")
  local messages = chat.get_messages()

  local parts = {}

  -- Model indicator
  table.insert(parts, cfg.model)

  -- Message count
  if #messages > 0 then
    table.insert(parts, string.format("[%d msgs]", #messages))
  end

  return table.concat(parts, " ")
end

---Check if Fabric is initialized
---@return boolean
function M.is_initialized()
  return initialized
end

---Get current configuration
---@return FabricConfig
function M.get_config()
  return config.get()
end

-- Export submodules for direct access
M.config = config
M.api = require("fabric.api")
M.chat = require("fabric.chat")
M.ui = ui
M.diff = require("fabric.diff")
M.commands = commands
M.keymaps = keymaps
M.telescope = telescope

return M
