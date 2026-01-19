---@class FabricConfig
---@field api_url string Fabric API URL
---@field model string Default model to use
---@field keymaps FabricKeymaps Keymap configuration
---@field ui FabricUI UI configuration
---@field timeout number Request timeout in milliseconds
---@field stream boolean Enable streaming responses

---@class FabricKeymaps
---@field chat string|false Open chat window
---@field ask string|false Quick ask prompt
---@field explain string|false Explain selection
---@field fix string|false Fix selection
---@field refactor string|false Refactor selection
---@field review string|false Review buffer

---@class FabricUI
---@field chat_width number Chat window width
---@field chat_height number Chat window height (for float)
---@field chat_position string Position: 'right', 'left', 'bottom', 'float'
---@field border string Border style for floating windows
---@field icons FabricIcons Icons configuration

---@class FabricIcons
---@field user string User message icon
---@field assistant string Assistant message icon
---@field thinking string Thinking indicator
---@field error string Error indicator

local M = {}

---@type FabricConfig
M.defaults = {
  api_url = "http://localhost:3000",
  model = "claude-3.5-sonnet",
  timeout = 60000,
  stream = true,

  keymaps = {
    chat = "<leader>fc",
    ask = "<leader>fa",
    explain = "<leader>fe",
    fix = "<leader>fx",
    refactor = "<leader>fr",
    review = "<leader>fv",
  },

  ui = {
    chat_width = 80,
    chat_height = 0.8,
    chat_position = "right",
    border = "rounded",
    icons = {
      user = ">",
      assistant = "<",
      thinking = "...",
      error = "!",
    },
  },
}

---@type FabricConfig
M.options = {}

---Initialize configuration with user options
---@param opts? FabricConfig User configuration
function M.setup(opts)
  M.options = vim.tbl_deep_extend("force", {}, M.defaults, opts or {})
end

---Get current configuration
---@return FabricConfig
function M.get()
  if vim.tbl_isempty(M.options) then
    M.setup()
  end
  return M.options
end

return M
