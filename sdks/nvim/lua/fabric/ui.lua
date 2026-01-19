---@class FabricUI
---UI components for Fabric plugin
local M = {}

local config = require("fabric.config")

---@class WindowOpts
---@field title? string Window title
---@field width? number Window width
---@field height? number Window height
---@field row? number Window row position
---@field col? number Window column position
---@field border? string Border style
---@field focusable? boolean Whether window is focusable
---@field zindex? number Window z-index

---Create a floating window
---@param opts WindowOpts Window options
---@return number buf Buffer number
---@return number win Window number
function M.create_float(opts)
  local cfg = config.get()
  opts = opts or {}

  local width = opts.width or cfg.ui.chat_width
  local height = opts.height or math.floor(vim.o.lines * cfg.ui.chat_height)

  -- Calculate centered position
  local row = opts.row or math.floor((vim.o.lines - height) / 2)
  local col = opts.col or math.floor((vim.o.columns - width) / 2)

  local buf = vim.api.nvim_create_buf(false, true)

  local win_opts = {
    relative = "editor",
    width = width,
    height = height,
    row = row,
    col = col,
    style = "minimal",
    border = opts.border or cfg.ui.border,
    title = opts.title or " Fabric ",
    title_pos = "center",
    focusable = opts.focusable ~= false,
    zindex = opts.zindex or 50,
  }

  local win = vim.api.nvim_open_win(buf, true, win_opts)

  -- Set buffer options
  vim.bo[buf].buftype = "nofile"
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].swapfile = false
  vim.bo[buf].filetype = "fabric"

  -- Set window options
  vim.wo[win].wrap = true
  vim.wo[win].linebreak = true
  vim.wo[win].cursorline = true
  vim.wo[win].number = false
  vim.wo[win].relativenumber = false
  vim.wo[win].signcolumn = "no"

  return buf, win
end

---Create a split window
---@param position string 'right', 'left', 'bottom', 'top'
---@param size? number Window size
---@return number buf Buffer number
---@return number win Window number
function M.create_split(position, size)
  local cfg = config.get()
  size = size or cfg.ui.chat_width

  local cmd
  if position == "right" then
    cmd = "botright " .. size .. "vsplit"
  elseif position == "left" then
    cmd = "topleft " .. size .. "vsplit"
  elseif position == "bottom" then
    cmd = "botright " .. size .. "split"
  elseif position == "top" then
    cmd = "topleft " .. size .. "split"
  else
    cmd = "botright " .. size .. "vsplit"
  end

  vim.cmd(cmd)
  local win = vim.api.nvim_get_current_win()
  local buf = vim.api.nvim_create_buf(false, true)
  vim.api.nvim_win_set_buf(win, buf)

  -- Set buffer options
  vim.bo[buf].buftype = "nofile"
  vim.bo[buf].bufhidden = "wipe"
  vim.bo[buf].swapfile = false
  vim.bo[buf].filetype = "fabric"

  -- Set window options
  vim.wo[win].wrap = true
  vim.wo[win].linebreak = true
  vim.wo[win].cursorline = true
  vim.wo[win].number = false
  vim.wo[win].relativenumber = false
  vim.wo[win].signcolumn = "no"
  vim.wo[win].winfixwidth = true

  return buf, win
end

---Create an input prompt
---@param prompt string Prompt text
---@param callback fun(input: string|nil) Called with user input
function M.input(prompt, callback)
  vim.ui.input({ prompt = prompt }, callback)
end

---Create a selection menu
---@param items string[] Items to select from
---@param opts table Options for vim.ui.select
---@param callback fun(item: string|nil, idx: number|nil) Called with selection
function M.select(items, opts, callback)
  vim.ui.select(items, opts, callback)
end

---Show a notification
---@param msg string Message to display
---@param level? number vim.log.levels.*
function M.notify(msg, level)
  vim.notify(msg, level or vim.log.levels.INFO, { title = "Fabric" })
end

---Show an error notification
---@param msg string Error message
function M.error(msg)
  M.notify(msg, vim.log.levels.ERROR)
end

---Show a warning notification
---@param msg string Warning message
function M.warn(msg)
  M.notify(msg, vim.log.levels.WARN)
end

---Set virtual text on a line
---@param buf number Buffer number
---@param line number Line number (0-indexed)
---@param text string Virtual text content
---@param hl_group? string Highlight group
---@return number extmark_id Extmark ID
function M.set_virtual_text(buf, line, text, hl_group)
  local ns = vim.api.nvim_create_namespace("fabric_virtual")
  return vim.api.nvim_buf_set_extmark(buf, ns, line, 0, {
    virt_text = { { text, hl_group or "Comment" } },
    virt_text_pos = "eol",
  })
end

---Clear virtual text from buffer
---@param buf number Buffer number
function M.clear_virtual_text(buf)
  local ns = vim.api.nvim_create_namespace("fabric_virtual")
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
end

---Create inline code suggestion
---@param buf number Buffer number
---@param start_line number Start line (0-indexed)
---@param lines string[] Lines to show as suggestion
---@return number[] extmark_ids Extmark IDs for cleanup
function M.show_inline_suggestion(buf, start_line, lines)
  local ns = vim.api.nvim_create_namespace("fabric_suggestion")
  local ids = {}

  for i, line in ipairs(lines) do
    local id = vim.api.nvim_buf_set_extmark(buf, ns, start_line + i - 1, 0, {
      virt_lines = { { { line, "FabricSuggestion" } } },
      virt_lines_above = false,
    })
    table.insert(ids, id)
  end

  return ids
end

---Clear inline suggestions
---@param buf number Buffer number
function M.clear_inline_suggestion(buf)
  local ns = vim.api.nvim_create_namespace("fabric_suggestion")
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
end

---Create a spinner indicator
---@param buf number Buffer number
---@param line number Line number (0-indexed)
---@return function stop Function to stop the spinner
function M.spinner(buf, line)
  local frames = { "|", "/", "-", "\\" }
  local frame_idx = 1
  local ns = vim.api.nvim_create_namespace("fabric_spinner")
  local timer = vim.loop.new_timer()
  local extmark_id

  local function update()
    if not vim.api.nvim_buf_is_valid(buf) then
      timer:stop()
      return
    end

    if extmark_id then
      pcall(vim.api.nvim_buf_del_extmark, buf, ns, extmark_id)
    end

    extmark_id = vim.api.nvim_buf_set_extmark(buf, ns, line, 0, {
      virt_text = { { " " .. frames[frame_idx] .. " ", "FabricSpinner" } },
      virt_text_pos = "eol",
    })

    frame_idx = (frame_idx % #frames) + 1
  end

  update()
  timer:start(100, 100, vim.schedule_wrap(update))

  return function()
    timer:stop()
    timer:close()
    if extmark_id then
      pcall(vim.api.nvim_buf_del_extmark, buf, ns, extmark_id)
    end
  end
end

---Setup highlight groups
function M.setup_highlights()
  local groups = {
    FabricUser = { link = "Statement" },
    FabricAssistant = { link = "String" },
    FabricCode = { link = "Comment" },
    FabricBorder = { link = "FloatBorder" },
    FabricTitle = { link = "Title" },
    FabricSuggestion = { link = "DiffAdd" },
    FabricSpinner = { link = "Special" },
    FabricError = { link = "ErrorMsg" },
  }

  for group, opts in pairs(groups) do
    vim.api.nvim_set_hl(0, group, opts)
  end
end

return M
