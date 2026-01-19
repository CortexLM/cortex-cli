---@class FabricChat
---Chat window and buffer management
local M = {}

local config = require("fabric.config")
local api = require("fabric.api")
local ui = require("fabric.ui")

---@class ChatState
---@field buf number|nil Buffer number
---@field win number|nil Window number
---@field messages FabricMessage[] Conversation history
---@field current_handle userdata|nil Current request handle
---@field is_streaming boolean Whether currently streaming

---@type ChatState
local state = {
  buf = nil,
  win = nil,
  messages = {},
  current_handle = nil,
  is_streaming = false,
}

local ns_id = vim.api.nvim_create_namespace("fabric_chat")

---Check if chat window is valid
---@return boolean
local function is_valid()
  return state.buf
    and vim.api.nvim_buf_is_valid(state.buf)
    and state.win
    and vim.api.nvim_win_is_valid(state.win)
end

---Render messages to buffer
local function render_messages()
  if not is_valid() then return end

  local cfg = config.get()
  local icons = cfg.ui.icons
  local lines = {}
  local highlights = {}

  for _, msg in ipairs(state.messages) do
    local icon = msg.role == "user" and icons.user or icons.assistant
    local hl = msg.role == "user" and "FabricUser" or "FabricAssistant"

    -- Add message header
    local header = icon .. " " .. msg.role:sub(1, 1):upper() .. msg.role:sub(2)
    table.insert(lines, header)
    table.insert(highlights, { line = #lines - 1, hl = hl })

    -- Add message content
    for line in msg.content:gmatch("[^\n]*") do
      table.insert(lines, "  " .. line)
    end

    -- Add separator
    table.insert(lines, "")
  end

  -- Add thinking indicator if streaming
  if state.is_streaming then
    table.insert(lines, icons.thinking .. " Thinking...")
  end

  vim.bo[state.buf].modifiable = true
  vim.api.nvim_buf_set_lines(state.buf, 0, -1, false, lines)
  vim.bo[state.buf].modifiable = false

  -- Apply highlights
  vim.api.nvim_buf_clear_namespace(state.buf, ns_id, 0, -1)
  for _, hl in ipairs(highlights) do
    vim.api.nvim_buf_add_highlight(state.buf, ns_id, hl.hl, hl.line, 0, -1)
  end

  -- Scroll to bottom
  if is_valid() then
    local line_count = vim.api.nvim_buf_line_count(state.buf)
    vim.api.nvim_win_set_cursor(state.win, { line_count, 0 })
  end
end

---Append content to the last assistant message
---@param content string Content to append
local function append_content(content)
  if #state.messages == 0 or state.messages[#state.messages].role ~= "assistant" then
    table.insert(state.messages, { role = "assistant", content = "" })
  end

  state.messages[#state.messages].content = state.messages[#state.messages].content .. content
  render_messages()
end

---Setup buffer keymaps
---@param buf number Buffer number
local function setup_keymaps(buf)
  local opts = { buffer = buf, silent = true }

  -- Close chat
  vim.keymap.set("n", "q", function()
    M.close()
  end, opts)

  vim.keymap.set("n", "<Esc>", function()
    M.close()
  end, opts)

  -- New message
  vim.keymap.set("n", "i", function()
    M.prompt()
  end, opts)

  vim.keymap.set("n", "<CR>", function()
    M.prompt()
  end, opts)

  -- Cancel current request
  vim.keymap.set("n", "<C-c>", function()
    M.cancel()
  end, opts)

  -- Clear conversation
  vim.keymap.set("n", "C", function()
    M.clear()
  end, opts)

  -- Copy last response
  vim.keymap.set("n", "y", function()
    M.copy_last_response()
  end, opts)
end

---Open chat window
---@param opts? { position?: string, initial_message?: string }
function M.open(opts)
  opts = opts or {}
  local cfg = config.get()

  -- If already open, focus it
  if is_valid() then
    vim.api.nvim_set_current_win(state.win)
    return
  end

  -- Create window based on position
  local position = opts.position or cfg.ui.chat_position
  if position == "float" then
    state.buf, state.win = ui.create_float({ title = " Fabric Chat " })
  else
    state.buf, state.win = ui.create_split(position, cfg.ui.chat_width)
  end

  -- Setup buffer
  vim.bo[state.buf].modifiable = false
  vim.bo[state.buf].filetype = "fabric-chat"

  setup_keymaps(state.buf)
  render_messages()

  -- Auto-close on buffer leave
  vim.api.nvim_create_autocmd("BufLeave", {
    buffer = state.buf,
    once = true,
    callback = function()
      -- Only close if user moved to a different buffer
      vim.defer_fn(function()
        if is_valid() and vim.api.nvim_get_current_win() ~= state.win then
          -- Keep the chat open, just unfocused
        end
      end, 100)
    end,
  })

  -- Send initial message if provided
  if opts.initial_message then
    M.send(opts.initial_message)
  end
end

---Close chat window
function M.close()
  M.cancel()

  if state.win and vim.api.nvim_win_is_valid(state.win) then
    vim.api.nvim_win_close(state.win, true)
  end

  state.buf = nil
  state.win = nil
end

---Toggle chat window
function M.toggle()
  if is_valid() then
    M.close()
  else
    M.open()
  end
end

---Prompt for input and send message
function M.prompt()
  ui.input("Message: ", function(input)
    if input and input ~= "" then
      M.send(input)
    end
  end)
end

---Send a message
---@param message string User message
function M.send(message)
  if state.is_streaming then
    ui.warn("Already processing a request")
    return
  end

  -- Ensure chat is open
  if not is_valid() then
    M.open()
  end

  -- Add user message
  table.insert(state.messages, { role = "user", content = message })
  render_messages()

  -- Start streaming response
  state.is_streaming = true
  render_messages()

  local cfg = config.get()

  if cfg.stream then
    state.current_handle = api.chat_stream(state.messages, function(chunk)
      append_content(chunk)
    end, function(err)
      state.is_streaming = false
      state.current_handle = nil

      if err then
        ui.error(err)
        -- Remove failed assistant message if any
        if #state.messages > 0 and state.messages[#state.messages].role == "assistant" then
          table.remove(state.messages)
        end
      end

      render_messages()
    end)
  else
    api.chat(state.messages, function(response, err)
      state.is_streaming = false
      state.current_handle = nil

      if err then
        ui.error(err)
      elseif response then
        table.insert(state.messages, { role = "assistant", content = response.content })
      end

      render_messages()
    end)
  end
end

---Cancel current request
function M.cancel()
  if state.current_handle then
    api.cancel(state.current_handle)
    state.current_handle = nil
  end

  state.is_streaming = false
  render_messages()
end

---Clear conversation
function M.clear()
  M.cancel()
  state.messages = {}
  render_messages()
  ui.notify("Conversation cleared")
end

---Copy last assistant response to clipboard
function M.copy_last_response()
  for i = #state.messages, 1, -1 do
    if state.messages[i].role == "assistant" then
      vim.fn.setreg("+", state.messages[i].content)
      ui.notify("Response copied to clipboard")
      return
    end
  end
  ui.warn("No assistant response to copy")
end

---Get current conversation
---@return FabricMessage[]
function M.get_messages()
  return state.messages
end

---Set conversation messages
---@param messages FabricMessage[]
function M.set_messages(messages)
  state.messages = messages
  if is_valid() then
    render_messages()
  end
end

---Add system message
---@param content string System message content
function M.add_system_message(content)
  table.insert(state.messages, 1, { role = "system", content = content })
end

return M
