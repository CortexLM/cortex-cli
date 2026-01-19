---@class FabricCommands
---User commands for Fabric plugin
local M = {}

local config = require("fabric.config")
local api = require("fabric.api")
local chat = require("fabric.chat")
local diff = require("fabric.diff")
local ui = require("fabric.ui")

---Get visual selection
---@return string[] lines Selected lines
---@return number start_line Start line (1-indexed)
---@return number end_line End line (1-indexed)
local function get_visual_selection()
  local start_pos = vim.fn.getpos("'<")
  local end_pos = vim.fn.getpos("'>")
  local start_line = start_pos[2]
  local end_line = end_pos[2]

  local lines = vim.api.nvim_buf_get_lines(0, start_line - 1, end_line, false)
  return lines, start_line, end_line
end

---Get current buffer content
---@return string content Buffer content
---@return string filetype Buffer filetype
local function get_buffer_content()
  local lines = vim.api.nvim_buf_get_lines(0, 0, -1, false)
  local content = table.concat(lines, "\n")
  local filetype = vim.bo.filetype
  return content, filetype
end

---Process code modification request
---@param prompt string Prompt to send
---@param code string Code to process
---@param filetype string File type
---@param start_line number Start line
---@param end_line number End line
---@param callback fun(response: string) Callback with response
local function process_code(prompt, code, filetype, start_line, end_line, callback)
  local full_prompt = string.format(
    "%s\n\nCode (%s):\n```%s\n%s\n```",
    prompt,
    filetype,
    filetype,
    code
  )

  local messages = {
    { role = "system", content = "You are a helpful coding assistant. When providing code modifications, return ONLY the modified code without explanations, wrapped in a code block." },
    { role = "user", content = full_prompt },
  }

  ui.notify("Processing...")

  api.chat(messages, function(response, err)
    if err then
      ui.error(err)
      return
    end

    if response then
      callback(response.content)
    end
  end)
end

---Open chat window
---@param opts? { position?: string }
function M.chat(opts)
  chat.open(opts)
end

---Quick ask without chat window
---@param prompt string Question to ask
function M.ask(prompt)
  if not prompt or prompt == "" then
    ui.input("Ask: ", function(input)
      if input and input ~= "" then
        M.ask(input)
      end
    end)
    return
  end

  chat.open({ initial_message = prompt })
end

---Explain selected code
function M.explain()
  local lines, start_line, end_line = get_visual_selection()
  local code = table.concat(lines, "\n")
  local filetype = vim.bo.filetype

  if code == "" then
    ui.warn("No code selected")
    return
  end

  local prompt = "Explain this code in detail. What does it do, how does it work, and are there any potential issues?"

  chat.open()
  chat.add_system_message("You are a helpful coding assistant that explains code clearly and concisely.")

  local full_message = string.format(
    "%s\n\n```%s\n%s\n```",
    prompt,
    filetype,
    code
  )

  chat.send(full_message)
end

---Fix selected code
function M.fix()
  local lines, start_line, end_line = get_visual_selection()
  local code = table.concat(lines, "\n")
  local filetype = vim.bo.filetype
  local buf = vim.api.nvim_get_current_buf()

  if code == "" then
    ui.warn("No code selected")
    return
  end

  local prompt = "Fix any bugs, errors, or issues in this code. Return only the corrected code."

  process_code(prompt, code, filetype, start_line, end_line, function(response)
    diff.show(buf, start_line, end_line, response)
  end)
end

---Refactor selected code
function M.refactor()
  local lines, start_line, end_line = get_visual_selection()
  local code = table.concat(lines, "\n")
  local filetype = vim.bo.filetype
  local buf = vim.api.nvim_get_current_buf()

  if code == "" then
    ui.warn("No code selected")
    return
  end

  ui.input("Refactor instructions (optional): ", function(instructions)
    local prompt = "Refactor this code to improve readability, maintainability, and follow best practices."
    if instructions and instructions ~= "" then
      prompt = prompt .. " " .. instructions
    end
    prompt = prompt .. " Return only the refactored code."

    process_code(prompt, code, filetype, start_line, end_line, function(response)
      diff.show(buf, start_line, end_line, response)
    end)
  end)
end

---Review current buffer
function M.review()
  local content, filetype = get_buffer_content()

  if content == "" then
    ui.warn("Buffer is empty")
    return
  end

  local prompt = string.format(
    [[Review this %s code for:
1. Bugs and potential errors
2. Performance issues
3. Security vulnerabilities
4. Code style and best practices
5. Suggestions for improvement

Provide a structured review with specific line references where applicable.

```%s
%s
```]],
    filetype,
    filetype,
    content
  )

  chat.open()
  chat.add_system_message("You are an expert code reviewer. Provide thorough, constructive feedback.")
  chat.send(prompt)
end

---Switch model
---@param model? string Model name
function M.model(model)
  if model and model ~= "" then
    local cfg = config.get()
    cfg.model = model
    ui.notify("Model set to: " .. model)
    return
  end

  -- List available models
  api.list_models(function(models, err)
    if err then
      ui.error(err)
      return
    end

    if not models or #models == 0 then
      ui.warn("No models available")
      return
    end

    ui.select(models, {
      prompt = "Select model:",
      format_item = function(item)
        local cfg = config.get()
        if item == cfg.model then
          return item .. " (current)"
        end
        return item
      end,
    }, function(choice)
      if choice then
        M.model(choice)
      end
    end)
  end)
end

---Browse chat history
function M.history()
  api.get_history(function(history, err)
    if err then
      ui.error(err)
      return
    end

    if not history or #history == 0 then
      ui.warn("No chat history")
      return
    end

    local items = {}
    for _, conv in ipairs(history) do
      local preview = conv.messages and conv.messages[1] and conv.messages[1].content or "Empty"
      preview = preview:sub(1, 50):gsub("\n", " ")
      table.insert(items, {
        id = conv.id,
        title = conv.title or preview,
        messages = conv.messages,
      })
    end

    ui.select(vim.tbl_map(function(item) return item.title end, items), {
      prompt = "Chat history:",
    }, function(_, idx)
      if idx then
        local selected = items[idx]
        chat.set_messages(selected.messages or {})
        chat.open()
      end
    end)
  end)
end

---Generate code from prompt
---@param prompt? string Generation prompt
function M.generate(prompt)
  if not prompt or prompt == "" then
    ui.input("Generate: ", function(input)
      if input and input ~= "" then
        M.generate(input)
      end
    end)
    return
  end

  local filetype = vim.bo.filetype
  local full_prompt = string.format(
    "Generate %s code for: %s\n\nReturn only the code without explanations.",
    filetype ~= "" and filetype or "code",
    prompt
  )

  local messages = {
    { role = "system", content = "You are a code generator. Return only code without explanations." },
    { role = "user", content = full_prompt },
  }

  ui.notify("Generating...")

  api.chat(messages, function(response, err)
    if err then
      ui.error(err)
      return
    end

    if response then
      local code = diff.extract_code(response.content)
      local lines = vim.split(code, "\n")

      -- Insert at cursor position
      local row = vim.api.nvim_win_get_cursor(0)[1]
      vim.api.nvim_buf_set_lines(0, row, row, false, lines)
      ui.notify("Code generated")
    end
  end)
end

---Setup user commands
function M.setup()
  -- Main commands
  vim.api.nvim_create_user_command("FabricChat", function(opts)
    M.chat({ position = opts.args ~= "" and opts.args or nil })
  end, {
    nargs = "?",
    desc = "Open Fabric chat window",
    complete = function()
      return { "float", "right", "left", "bottom", "top" }
    end,
  })

  vim.api.nvim_create_user_command("FabricAsk", function(opts)
    M.ask(opts.args)
  end, {
    nargs = "*",
    desc = "Ask Fabric a question",
  })

  vim.api.nvim_create_user_command("FabricExplain", function()
    M.explain()
  end, {
    range = true,
    desc = "Explain selected code",
  })

  vim.api.nvim_create_user_command("FabricFix", function()
    M.fix()
  end, {
    range = true,
    desc = "Fix selected code",
  })

  vim.api.nvim_create_user_command("FabricRefactor", function()
    M.refactor()
  end, {
    range = true,
    desc = "Refactor selected code",
  })

  vim.api.nvim_create_user_command("FabricReview", function()
    M.review()
  end, {
    desc = "Review current buffer",
  })

  vim.api.nvim_create_user_command("FabricModel", function(opts)
    M.model(opts.args ~= "" and opts.args or nil)
  end, {
    nargs = "?",
    desc = "Switch Fabric model",
  })

  vim.api.nvim_create_user_command("FabricHistory", function()
    M.history()
  end, {
    desc = "Browse chat history",
  })

  vim.api.nvim_create_user_command("FabricGenerate", function(opts)
    M.generate(opts.args)
  end, {
    nargs = "*",
    desc = "Generate code from prompt",
  })

  vim.api.nvim_create_user_command("FabricClear", function()
    chat.clear()
  end, {
    desc = "Clear chat history",
  })

  vim.api.nvim_create_user_command("FabricCancel", function()
    chat.cancel()
  end, {
    desc = "Cancel current request",
  })
end

return M
