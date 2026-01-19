---@class FabricKeymaps
---Default keybindings for Fabric plugin
local M = {}

local config = require("fabric.config")
local commands = require("fabric.commands")
local chat = require("fabric.chat")

---Setup keymaps based on configuration
function M.setup()
  local cfg = config.get()
  local keymaps = cfg.keymaps

  -- Helper to create keymap
  local function map(mode, lhs, rhs, desc)
    if lhs and lhs ~= "" then
      vim.keymap.set(mode, lhs, rhs, { silent = true, desc = "Fabric: " .. desc })
    end
  end

  -- Normal mode keymaps
  if keymaps.chat then
    map("n", keymaps.chat, function()
      chat.toggle()
    end, "Toggle chat")
  end

  if keymaps.ask then
    map("n", keymaps.ask, function()
      commands.ask()
    end, "Quick ask")
  end

  -- Visual mode keymaps
  if keymaps.explain then
    map("v", keymaps.explain, function()
      vim.cmd("normal! ")  -- Exit visual mode
      commands.explain()
    end, "Explain selection")
  end

  if keymaps.fix then
    map("v", keymaps.fix, function()
      vim.cmd("normal! ")
      commands.fix()
    end, "Fix selection")
  end

  if keymaps.refactor then
    map("v", keymaps.refactor, function()
      vim.cmd("normal! ")
      commands.refactor()
    end, "Refactor selection")
  end

  if keymaps.review then
    map("n", keymaps.review, function()
      commands.review()
    end, "Review buffer")
  end
end

---Remove all Fabric keymaps
function M.clear()
  local cfg = config.get()
  local keymaps = cfg.keymaps

  for _, lhs in pairs(keymaps) do
    if lhs and lhs ~= "" then
      pcall(vim.keymap.del, "n", lhs)
      pcall(vim.keymap.del, "v", lhs)
    end
  end
end

return M
