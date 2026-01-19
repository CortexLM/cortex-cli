-- Fabric CLI Neovim Plugin
-- Auto-loaded plugin entry point

-- Prevent loading twice
if vim.g.loaded_fabric then
  return
end
vim.g.loaded_fabric = true

-- Check Neovim version
if vim.fn.has("nvim-0.8") ~= 1 then
  vim.api.nvim_err_writeln("Fabric requires Neovim 0.8 or later")
  return
end

-- Lazy load the plugin on first command or keymap use
local function ensure_setup()
  local fabric = require("fabric")
  if not fabric.is_initialized() then
    fabric.setup()
  end
end

-- Create commands that trigger setup on first use
local commands = {
  "FabricChat",
  "FabricAsk",
  "FabricExplain",
  "FabricFix",
  "FabricRefactor",
  "FabricReview",
  "FabricModel",
  "FabricHistory",
  "FabricGenerate",
  "FabricClear",
  "FabricCancel",
}

-- Create placeholder commands that setup and then execute
for _, cmd in ipairs(commands) do
  vim.api.nvim_create_user_command(cmd, function(opts)
    ensure_setup()
    -- Re-execute the command now that real commands are registered
    vim.cmd(cmd .. " " .. (opts.args or ""))
  end, {
    nargs = "*",
    range = true,
    desc = "Fabric: " .. cmd:gsub("Fabric", ""),
  })
end

-- Expose setup function globally
vim.api.nvim_create_user_command("FabricSetup", function()
  require("fabric").setup()
  vim.notify("Fabric initialized", vim.log.levels.INFO)
end, {
  desc = "Initialize Fabric plugin",
})
