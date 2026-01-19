---@class FabricDiff
---Inline diff view for code changes
local M = {}

local ui = require("fabric.ui")

---@class DiffState
---@field buf number|nil Original buffer
---@field original_lines string[] Original content
---@field suggested_lines string[] Suggested content
---@field diff_buf number|nil Diff buffer
---@field diff_win number|nil Diff window
---@field applied boolean Whether changes were applied

---@type DiffState
local state = {
  buf = nil,
  original_lines = {},
  suggested_lines = {},
  diff_buf = nil,
  diff_win = nil,
  applied = false,
}

local ns_id = vim.api.nvim_create_namespace("fabric_diff")

---Parse code from AI response (extracts code blocks)
---@param response string AI response
---@return string code Extracted code
function M.extract_code(response)
  -- Try to extract code from markdown code blocks
  local code = response:match("```%w*\n(.-)\n```")
  if code then
    return code
  end

  -- Try to find indented code block
  code = response:match("\n    (.-)\n[^\n ]")
  if code then
    return code
  end

  -- Return as-is if no code block found
  return response
end

---Split string into lines
---@param str string
---@return string[]
local function split_lines(str)
  local lines = {}
  for line in str:gmatch("[^\n]*") do
    table.insert(lines, line)
  end
  -- Remove trailing empty line if present
  if #lines > 0 and lines[#lines] == "" then
    table.remove(lines)
  end
  return lines
end

---Compute simple diff between two arrays of lines
---@param original string[]
---@param suggested string[]
---@return table[] diff_items
local function compute_diff(original, suggested)
  local items = {}
  local i, j = 1, 1
  local max_orig, max_sugg = #original, #suggested

  while i <= max_orig or j <= max_sugg do
    if i > max_orig then
      -- Remaining lines in suggested are additions
      while j <= max_sugg do
        table.insert(items, { type = "add", line = suggested[j], line_num = j })
        j = j + 1
      end
    elseif j > max_sugg then
      -- Remaining lines in original are deletions
      while i <= max_orig do
        table.insert(items, { type = "del", line = original[i], line_num = i })
        i = i + 1
      end
    elseif original[i] == suggested[j] then
      -- Lines match
      table.insert(items, { type = "same", line = original[i], line_num = i })
      i = i + 1
      j = j + 1
    else
      -- Lines differ - check if it's a modification or add/delete
      local found_in_suggested = false
      local found_in_original = false

      -- Look ahead in suggested for current original line
      for k = j + 1, math.min(j + 5, max_sugg) do
        if suggested[k] == original[i] then
          found_in_suggested = k
          break
        end
      end

      -- Look ahead in original for current suggested line
      for k = i + 1, math.min(i + 5, max_orig) do
        if original[k] == suggested[j] then
          found_in_original = k
          break
        end
      end

      if found_in_suggested and (not found_in_original or found_in_suggested - j < found_in_original - i) then
        -- Additions in suggested
        while j < found_in_suggested do
          table.insert(items, { type = "add", line = suggested[j], line_num = j })
          j = j + 1
        end
      elseif found_in_original then
        -- Deletions in original
        while i < found_in_original do
          table.insert(items, { type = "del", line = original[i], line_num = i })
          i = i + 1
        end
      else
        -- Modification
        table.insert(items, { type = "del", line = original[i], line_num = i })
        table.insert(items, { type = "add", line = suggested[j], line_num = j })
        i = i + 1
        j = j + 1
      end
    end
  end

  return items
end

---Show diff in a floating window
---@param buf number Original buffer
---@param start_line number Start line (1-indexed)
---@param end_line number End line (1-indexed)
---@param suggested string Suggested code
function M.show(buf, start_line, end_line, suggested)
  -- Close any existing diff
  M.close()

  state.buf = buf
  state.original_lines = vim.api.nvim_buf_get_lines(buf, start_line - 1, end_line, false)
  state.suggested_lines = split_lines(M.extract_code(suggested))
  state.applied = false

  -- Compute diff
  local diff_items = compute_diff(state.original_lines, state.suggested_lines)

  -- Create diff lines with highlighting info
  local lines = {}
  local highlights = {}

  table.insert(lines, "Fabric Diff - [a]ccept | [r]eject | [q]uit")
  table.insert(lines, string.rep("-", 50))

  for _, item in ipairs(diff_items) do
    local prefix, hl
    if item.type == "add" then
      prefix = "+ "
      hl = "DiffAdd"
    elseif item.type == "del" then
      prefix = "- "
      hl = "DiffDelete"
    else
      prefix = "  "
      hl = nil
    end

    table.insert(lines, prefix .. item.line)
    if hl then
      table.insert(highlights, { line = #lines - 1, hl = hl })
    end
  end

  -- Create floating window
  local width = math.min(100, vim.o.columns - 10)
  local height = math.min(#lines + 2, vim.o.lines - 10)

  state.diff_buf, state.diff_win = ui.create_float({
    title = " Fabric Diff ",
    width = width,
    height = height,
  })

  -- Set content
  vim.bo[state.diff_buf].modifiable = true
  vim.api.nvim_buf_set_lines(state.diff_buf, 0, -1, false, lines)
  vim.bo[state.diff_buf].modifiable = false

  -- Apply highlights
  for _, hl in ipairs(highlights) do
    vim.api.nvim_buf_add_highlight(state.diff_buf, ns_id, hl.hl, hl.line, 0, -1)
  end

  -- Setup keymaps
  local opts = { buffer = state.diff_buf, silent = true }

  vim.keymap.set("n", "a", function()
    M.accept()
  end, opts)

  vim.keymap.set("n", "r", function()
    M.reject()
  end, opts)

  vim.keymap.set("n", "q", function()
    M.close()
  end, opts)

  vim.keymap.set("n", "<Esc>", function()
    M.close()
  end, opts)

  vim.keymap.set("n", "<CR>", function()
    M.accept()
  end, opts)
end

---Accept the suggested changes
function M.accept()
  if not state.buf or not vim.api.nvim_buf_is_valid(state.buf) then
    ui.error("Original buffer no longer valid")
    M.close()
    return
  end

  -- Find the range in the original buffer
  local buf_lines = vim.api.nvim_buf_get_lines(state.buf, 0, -1, false)
  local start_idx = nil

  -- Find where original lines start
  for i = 1, #buf_lines - #state.original_lines + 1 do
    local match = true
    for j = 1, #state.original_lines do
      if buf_lines[i + j - 1] ~= state.original_lines[j] then
        match = false
        break
      end
    end
    if match then
      start_idx = i
      break
    end
  end

  if not start_idx then
    ui.error("Could not find original code in buffer")
    M.close()
    return
  end

  -- Replace the lines
  vim.api.nvim_buf_set_lines(
    state.buf,
    start_idx - 1,
    start_idx - 1 + #state.original_lines,
    false,
    state.suggested_lines
  )

  state.applied = true
  ui.notify("Changes applied")
  M.close()
end

---Reject the suggested changes
function M.reject()
  ui.notify("Changes rejected")
  M.close()
end

---Close the diff view
function M.close()
  if state.diff_win and vim.api.nvim_win_is_valid(state.diff_win) then
    vim.api.nvim_win_close(state.diff_win, true)
  end

  state.diff_buf = nil
  state.diff_win = nil
end

---Check if diff is currently shown
---@return boolean
function M.is_visible()
  return state.diff_win ~= nil and vim.api.nvim_win_is_valid(state.diff_win)
end

---Show inline diff using virtual text
---@param buf number Buffer number
---@param line number Line number (0-indexed)
---@param old_text string Original text
---@param new_text string New text
function M.show_inline(buf, line, old_text, new_text)
  local ns = vim.api.nvim_create_namespace("fabric_inline_diff")

  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)

  -- Show deletion with strikethrough
  if old_text ~= new_text then
    vim.api.nvim_buf_set_extmark(buf, ns, line, 0, {
      virt_lines_above = true,
      virt_lines = {
        { { "- " .. old_text, "DiffDelete" } },
        { { "+ " .. new_text, "DiffAdd" } },
      },
    })
  end
end

---Clear inline diff
---@param buf number Buffer number
function M.clear_inline(buf)
  local ns = vim.api.nvim_create_namespace("fabric_inline_diff")
  vim.api.nvim_buf_clear_namespace(buf, ns, 0, -1)
end

return M
