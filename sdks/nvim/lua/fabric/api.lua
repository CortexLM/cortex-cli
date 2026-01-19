---@class FabricAPI
---HTTP/WebSocket client for Fabric CLI
local M = {}

local config = require("fabric.config")
local uv = vim.loop or vim.uv

---@class FabricMessage
---@field role string 'user' | 'assistant' | 'system'
---@field content string Message content

---@class FabricRequest
---@field model string Model identifier
---@field messages FabricMessage[] Conversation messages
---@field stream? boolean Enable streaming

---@class FabricResponse
---@field id string Response ID
---@field model string Model used
---@field content string Response content
---@field usage? table Token usage stats

---Make HTTP request using curl
---@param method string HTTP method
---@param endpoint string API endpoint
---@param body? table Request body
---@param on_chunk? fun(chunk: string) Streaming callback
---@param on_done? fun(response: string|nil, err: string|nil) Completion callback
function M.request(method, endpoint, body, on_chunk, on_done)
  local cfg = config.get()
  local url = cfg.api_url .. endpoint

  local args = {
    "-s",
    "-X", method,
    "-H", "Content-Type: application/json",
    "-H", "Accept: application/json",
    "--max-time", tostring(math.floor(cfg.timeout / 1000)),
  }

  if body then
    table.insert(args, "-d")
    table.insert(args, vim.fn.json_encode(body))
  end

  table.insert(args, url)

  local stdout_chunks = {}
  local stderr_chunks = {}

  local stdout = uv.new_pipe(false)
  local stderr = uv.new_pipe(false)
  local handle

  local function cleanup()
    if stdout then stdout:close() end
    if stderr then stderr:close() end
    if handle then handle:close() end
  end

  handle = uv.spawn("curl", {
    args = args,
    stdio = { nil, stdout, stderr },
  }, function(code, _signal)
    cleanup()
    vim.schedule(function()
      if code ~= 0 then
        local err = table.concat(stderr_chunks, "")
        if on_done then on_done(nil, "Request failed: " .. err) end
      else
        local response = table.concat(stdout_chunks, "")
        if on_done then on_done(response, nil) end
      end
    end)
  end)

  if not handle then
    if on_done then on_done(nil, "Failed to spawn curl") end
    return
  end

  stdout:read_start(function(err, data)
    if err then return end
    if data then
      table.insert(stdout_chunks, data)
      if on_chunk then
        vim.schedule(function()
          on_chunk(data)
        end)
      end
    end
  end)

  stderr:read_start(function(err, data)
    if err then return end
    if data then
      table.insert(stderr_chunks, data)
    end
  end)

  return handle
end

---Make streaming request for chat completions
---@param messages FabricMessage[] Messages array
---@param on_chunk fun(content: string) Called for each content chunk
---@param on_done fun(err: string|nil) Called when complete
---@return userdata|nil handle Process handle for cancellation
function M.chat_stream(messages, on_chunk, on_done)
  local cfg = config.get()
  local url = cfg.api_url .. "/v1/chat/completions"

  local body = vim.fn.json_encode({
    model = cfg.model,
    messages = messages,
    stream = true,
  })

  local args = {
    "-s",
    "-N",
    "-X", "POST",
    "-H", "Content-Type: application/json",
    "-H", "Accept: text/event-stream",
    "--max-time", tostring(math.floor(cfg.timeout / 1000)),
    "-d", body,
    url,
  }

  local stderr_chunks = {}
  local buffer = ""

  local stdout = uv.new_pipe(false)
  local stderr = uv.new_pipe(false)
  local handle

  local function cleanup()
    if stdout then stdout:close() end
    if stderr then stderr:close() end
    if handle then handle:close() end
  end

  handle = uv.spawn("curl", {
    args = args,
    stdio = { nil, stdout, stderr },
  }, function(code, _signal)
    cleanup()
    vim.schedule(function()
      if code ~= 0 then
        local err = table.concat(stderr_chunks, "")
        on_done("Request failed: " .. err)
      else
        on_done(nil)
      end
    end)
  end)

  if not handle then
    on_done("Failed to spawn curl")
    return nil
  end

  stdout:read_start(function(err, data)
    if err then return end
    if data then
      buffer = buffer .. data
      -- Process SSE events
      while true do
        local line_end = buffer:find("\n")
        if not line_end then break end

        local line = buffer:sub(1, line_end - 1):gsub("\r$", "")
        buffer = buffer:sub(line_end + 1)

        if line:match("^data: ") then
          local json_str = line:sub(7)
          if json_str ~= "[DONE]" then
            local ok, parsed = pcall(vim.fn.json_decode, json_str)
            if ok and parsed then
              local delta = parsed.choices
                and parsed.choices[1]
                and parsed.choices[1].delta
              if delta and delta.content then
                vim.schedule(function()
                  on_chunk(delta.content)
                end)
              end
            end
          end
        end
      end
    end
  end)

  stderr:read_start(function(err, data)
    if err then return end
    if data then
      table.insert(stderr_chunks, data)
    end
  end)

  return handle
end

---Make non-streaming chat request
---@param messages FabricMessage[] Messages array
---@param callback fun(response: FabricResponse|nil, err: string|nil)
function M.chat(messages, callback)
  local cfg = config.get()

  M.request("POST", "/v1/chat/completions", {
    model = cfg.model,
    messages = messages,
    stream = false,
  }, nil, function(response, err)
    if err then
      callback(nil, err)
      return
    end

    local ok, parsed = pcall(vim.fn.json_decode, response)
    if not ok then
      callback(nil, "Failed to parse response")
      return
    end

    if parsed.error then
      callback(nil, parsed.error.message or "Unknown error")
      return
    end

    local content = parsed.choices
      and parsed.choices[1]
      and parsed.choices[1].message
      and parsed.choices[1].message.content

    callback({
      id = parsed.id,
      model = parsed.model,
      content = content or "",
      usage = parsed.usage,
    }, nil)
  end)
end

---List available models
---@param callback fun(models: string[]|nil, err: string|nil)
function M.list_models(callback)
  M.request("GET", "/v1/models", nil, nil, function(response, err)
    if err then
      callback(nil, err)
      return
    end

    local ok, parsed = pcall(vim.fn.json_decode, response)
    if not ok then
      callback(nil, "Failed to parse response")
      return
    end

    local models = {}
    if parsed.data then
      for _, model in ipairs(parsed.data) do
        table.insert(models, model.id)
      end
    end

    callback(models, nil)
  end)
end

---Get chat history
---@param callback fun(history: table[]|nil, err: string|nil)
function M.get_history(callback)
  M.request("GET", "/v1/history", nil, nil, function(response, err)
    if err then
      callback(nil, err)
      return
    end

    local ok, parsed = pcall(vim.fn.json_decode, response)
    if not ok then
      callback(nil, "Failed to parse response")
      return
    end

    callback(parsed.conversations or {}, nil)
  end)
end

---Cancel ongoing request
---@param handle userdata Process handle
function M.cancel(handle)
  if handle and not handle:is_closing() then
    handle:kill("sigterm")
  end
end

return M
