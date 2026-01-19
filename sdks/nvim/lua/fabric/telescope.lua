---@class FabricTelescope
---Telescope integration for Fabric plugin (optional)
local M = {}

local has_telescope, telescope = pcall(require, "telescope")
if not has_telescope then
  return M
end

local pickers = require("telescope.pickers")
local finders = require("telescope.finders")
local conf = require("telescope.config").values
local actions = require("telescope.actions")
local action_state = require("telescope.actions.state")
local previewers = require("telescope.previewers")

local api = require("fabric.api")
local config = require("fabric.config")
local chat = require("fabric.chat")
local ui = require("fabric.ui")

---Telescope picker for models
---@param opts? table Telescope options
function M.models(opts)
  opts = opts or {}

  api.list_models(function(models, err)
    if err then
      ui.error(err)
      return
    end

    if not models or #models == 0 then
      ui.warn("No models available")
      return
    end

    vim.schedule(function()
      pickers.new(opts, {
        prompt_title = "Fabric Models",
        finder = finders.new_table({
          results = models,
          entry_maker = function(entry)
            local cfg = config.get()
            local display = entry
            if entry == cfg.model then
              display = entry .. " (current)"
            end
            return {
              value = entry,
              display = display,
              ordinal = entry,
            }
          end,
        }),
        sorter = conf.generic_sorter(opts),
        attach_mappings = function(prompt_bufnr, _map)
          actions.select_default:replace(function()
            actions.close(prompt_bufnr)
            local selection = action_state.get_selected_entry()
            if selection then
              local cfg = config.get()
              cfg.model = selection.value
              ui.notify("Model set to: " .. selection.value)
            end
          end)
          return true
        end,
      }):find()
    end)
  end)
end

---Telescope picker for chat history
---@param opts? table Telescope options
function M.history(opts)
  opts = opts or {}

  api.get_history(function(history, err)
    if err then
      ui.error(err)
      return
    end

    if not history or #history == 0 then
      ui.warn("No chat history")
      return
    end

    vim.schedule(function()
      pickers.new(opts, {
        prompt_title = "Fabric Chat History",
        finder = finders.new_table({
          results = history,
          entry_maker = function(entry)
            local preview = entry.messages and entry.messages[1] and entry.messages[1].content or "Empty"
            preview = preview:sub(1, 50):gsub("\n", " ")
            return {
              value = entry,
              display = entry.title or preview,
              ordinal = entry.title or preview,
            }
          end,
        }),
        sorter = conf.generic_sorter(opts),
        previewer = previewers.new_buffer_previewer({
          title = "Conversation Preview",
          define_preview = function(self, entry, _status)
            local lines = {}
            local messages = entry.value.messages or {}

            for _, msg in ipairs(messages) do
              local role = msg.role:sub(1, 1):upper() .. msg.role:sub(2)
              table.insert(lines, "--- " .. role .. " ---")
              for line in msg.content:gmatch("[^\n]*") do
                table.insert(lines, line)
              end
              table.insert(lines, "")
            end

            vim.api.nvim_buf_set_lines(self.state.bufnr, 0, -1, false, lines)
          end,
        }),
        attach_mappings = function(prompt_bufnr, _map)
          actions.select_default:replace(function()
            actions.close(prompt_bufnr)
            local selection = action_state.get_selected_entry()
            if selection then
              chat.set_messages(selection.value.messages or {})
              chat.open()
            end
          end)
          return true
        end,
      }):find()
    end)
  end)
end

---Telescope picker for prompts/actions
---@param opts? table Telescope options
function M.actions(opts)
  opts = opts or {}

  local fabric_actions = {
    { name = "Chat", desc = "Open chat window", action = "chat" },
    { name = "Ask", desc = "Quick question", action = "ask" },
    { name = "Explain", desc = "Explain selected code", action = "explain" },
    { name = "Fix", desc = "Fix selected code", action = "fix" },
    { name = "Refactor", desc = "Refactor selected code", action = "refactor" },
    { name = "Review", desc = "Review current buffer", action = "review" },
    { name = "Generate", desc = "Generate code", action = "generate" },
    { name = "Models", desc = "Select model", action = "models" },
    { name = "History", desc = "Browse chat history", action = "history" },
  }

  pickers.new(opts, {
    prompt_title = "Fabric Actions",
    finder = finders.new_table({
      results = fabric_actions,
      entry_maker = function(entry)
        return {
          value = entry,
          display = entry.name .. " - " .. entry.desc,
          ordinal = entry.name .. " " .. entry.desc,
        }
      end,
    }),
    sorter = conf.generic_sorter(opts),
    attach_mappings = function(prompt_bufnr, _map)
      actions.select_default:replace(function()
        actions.close(prompt_bufnr)
        local selection = action_state.get_selected_entry()
        if selection then
          local commands = require("fabric.commands")
          local action = selection.value.action

          if action == "chat" then
            commands.chat()
          elseif action == "ask" then
            commands.ask()
          elseif action == "explain" then
            commands.explain()
          elseif action == "fix" then
            commands.fix()
          elseif action == "refactor" then
            commands.refactor()
          elseif action == "review" then
            commands.review()
          elseif action == "generate" then
            commands.generate()
          elseif action == "models" then
            M.models()
          elseif action == "history" then
            M.history()
          end
        end
      end)
      return true
    end,
  }):find()
end

---Register Telescope extension
function M.setup()
  if not has_telescope then
    return
  end

  telescope.register_extension({
    exports = {
      fabric = M.actions,
      models = M.models,
      history = M.history,
    },
  })
end

return M
