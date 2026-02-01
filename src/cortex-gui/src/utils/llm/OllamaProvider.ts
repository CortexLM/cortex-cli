/**
 * Ollama Provider Implementation
 * Supports local LLM models with streaming and tool use
 */

import { BaseLLMProvider } from "./LLMProvider";
import {
  LLMProviderType,
  LLMModel,
  LLMRequestOptions,
  LLMResponse,
  LLMStreamChunk,
  LLMUsage,
  LLMToolCall,
  LLMMessage,
  LLMToolDefinition,
} from "./types";

const OLLAMA_API_URL = "http://localhost:11434";

interface OllamaMessage {
  role: "user" | "assistant" | "system" | "tool";
  content: string;
  tool_calls?: OllamaToolCall[];
  images?: string[];
  tool_name?: string;
}

interface OllamaToolCall {
  id?: string;
  function: {
    name: string;
    arguments: Record<string, unknown>;
  };
}

interface OllamaTool {
  type: "function";
  function: {
    name: string;
    description: string;
    parameters: {
      type: "object";
      properties: Record<string, unknown>;
      required?: string[];
    };
  };
}

interface OllamaRequest {
  model: string;
  messages: OllamaMessage[];
  stream: boolean;
  options?: {
    num_ctx?: number;
    num_predict?: number;
    temperature?: number;
    top_p?: number;
    stop?: string[];
  };
  tools?: OllamaTool[];
  keep_alive?: string;
}

interface OllamaResponse {
  model: string;
  created_at: string;
  message: OllamaMessage;
  done: boolean;
  done_reason?: string;
  prompt_eval_count?: number;
  eval_count?: number;
}

interface OllamaModelInfo {
  name: string;
  modified_at: string;
  size: number;
  digest: string;
  details: {
    format: string;
    family: string;
    families?: string[];
    parameter_size: string;
    quantization_level: string;
  };
}

interface OllamaModelShow {
  capabilities?: string[];
  model_info?: Record<string, unknown>;
}

export class OllamaProvider extends BaseLLMProvider {
  readonly type: LLMProviderType = "ollama";
  readonly name = "Ollama";

  private localModels: LLMModel[] = [];
  private modelsLoaded = false;

  protected checkConfiguration(): boolean {
    // Ollama doesn't require API key, just needs to be running
    return true;
  }

  protected initializeModels(): LLMModel[] {
    // Return cached models or default list
    return this.localModels.length > 0 ? this.localModels : this.getDefaultModels();
  }

  private getDefaultModels(): LLMModel[] {
    return [
      {
        id: "llama3.3:latest",
        name: "Llama 3.3",
        provider: "ollama",
        maxContextTokens: 128000,
        maxOutputTokens: 16384,
        supportsStreaming: true,
        supportsTools: true,
        supportsVision: false,
        description: "Meta's latest open model",
      },
      {
        id: "codellama:latest",
        name: "Code Llama",
        provider: "ollama",
        maxContextTokens: 16384,
        maxOutputTokens: 4096,
        supportsStreaming: true,
        supportsTools: false,
        supportsVision: false,
        description: "Code-specialized Llama",
      },
      {
        id: "mistral:latest",
        name: "Mistral",
        provider: "ollama",
        maxContextTokens: 32768,
        maxOutputTokens: 8192,
        supportsStreaming: true,
        supportsTools: true,
        supportsVision: false,
        description: "Mistral 7B",
      },
      {
        id: "mixtral:latest",
        name: "Mixtral",
        provider: "ollama",
        maxContextTokens: 32768,
        maxOutputTokens: 8192,
        supportsStreaming: true,
        supportsTools: true,
        supportsVision: false,
        description: "Mistral MoE model",
      },
      {
        id: "deepseek-coder:latest",
        name: "DeepSeek Coder",
        provider: "ollama",
        maxContextTokens: 16384,
        maxOutputTokens: 4096,
        supportsStreaming: true,
        supportsTools: false,
        supportsVision: false,
        description: "DeepSeek coding model",
      },
      {
        id: "qwen2.5-coder:latest",
        name: "Qwen 2.5 Coder",
        provider: "ollama",
        maxContextTokens: 32768,
        maxOutputTokens: 8192,
        supportsStreaming: true,
        supportsTools: true,
        supportsVision: false,
        description: "Alibaba's coding model",
      },
      {
        id: "phi4:latest",
        name: "Phi-4",
        provider: "ollama",
        maxContextTokens: 128000,
        maxOutputTokens: 16384,
        supportsStreaming: true,
        supportsTools: true,
        supportsVision: false,
        description: "Microsoft's small language model",
      },
    ];
  }

  async fetchLocalModels(): Promise<LLMModel[]> {
    if (this.modelsLoaded) {
      return this.localModels;
    }

    try {
      const response = await this.makeRequest(
        `${this.config.baseUrl || OLLAMA_API_URL}/api/tags`,
        { method: "GET" }
      );

      if (!response.ok) {
        return this.getDefaultModels();
      }

      const data: { models: OllamaModelInfo[] } = await response.json();
      
      const models: LLMModel[] = [];
      for (const model of data.models) {
        const capabilities = await this.getModelCapabilities(model.name);
        const maxTokens = this.inferMaxTokens(model.name);
        
        models.push({
          id: model.name,
          name: this.formatModelName(model.name),
          provider: "ollama",
          maxContextTokens: maxTokens,
          maxOutputTokens: Math.min(maxTokens, 16384),
          supportsStreaming: true,
          supportsTools: capabilities.supportsTools,
          supportsVision: capabilities.supportsVision,
          supportsThinking: capabilities.supportsThinking,
          description: `${model.details.parameter_size} - ${model.details.quantization_level}`,
        });
      }

      this.localModels = models.length > 0 ? models : this.getDefaultModels();
      this.modelsLoaded = true;
      return this.localModels;
    } catch {
      return this.getDefaultModels();
    }
  }

  private async getModelCapabilities(modelName: string): Promise<{
    supportsTools: boolean;
    supportsVision: boolean;
    supportsThinking: boolean;
  }> {
    try {
      const response = await this.makeRequest(
        `${this.config.baseUrl || OLLAMA_API_URL}/api/show`,
        {
          method: "POST",
          body: JSON.stringify({ name: modelName }),
        }
      );

      if (!response.ok) {
        return { supportsTools: false, supportsVision: false, supportsThinking: false };
      }

      const data: OllamaModelShow = await response.json();
      const capabilities = data.capabilities || [];

      return {
        supportsTools: capabilities.includes("tools"),
        supportsVision: capabilities.includes("vision"),
        supportsThinking: capabilities.includes("thinking"),
      };
    } catch {
      return { supportsTools: false, supportsVision: false, supportsThinking: false };
    }
  }

  private inferMaxTokens(modelName: string): number {
    const name = modelName.split(":")[0].toLowerCase();
    
    const tokenLimits: Record<string, number> = {
      "llama3.3": 128000,
      "llama3.2": 128000,
      "llama3.1": 128000,
      "llama3": 8192,
      "llama2": 4096,
      "codellama": 16384,
      "mistral": 32768,
      "mixtral": 32768,
      "phi4": 128000,
      "phi3": 128000,
      "qwen2.5": 32768,
      "qwen3": 128000,
      "deepseek-coder": 16384,
      "deepseek-r1": 128000,
      "deepseek-v3": 128000,
      "gemma2": 8192,
      "gemma3": 128000,
    };

    for (const [prefix, tokens] of Object.entries(tokenLimits)) {
      if (name.startsWith(prefix)) {
        return Math.min(tokens, 16384); // Cap for memory safety
      }
    }

    return 4096;
  }

  private formatModelName(modelName: string): string {
    const [name, tag] = modelName.split(":");
    const formatted = name
      .split(/[-_]/)
      .map(word => word.charAt(0).toUpperCase() + word.slice(1))
      .join(" ");
    
    return tag && tag !== "latest" ? `${formatted} (${tag})` : formatted;
  }

  protected async doComplete(options: LLMRequestOptions): Promise<LLMResponse> {
    const request = this.buildRequest(options);
    request.stream = false;

    const response = await this.makeRequest(
      `${this.config.baseUrl || OLLAMA_API_URL}/api/chat`,
      {
        method: "POST",
        body: JSON.stringify(request),
      }
    );

    if (!response.ok) {
      const body = await response.text();
      throw this.parseErrorResponse(response.status, body);
    }

    const data: OllamaResponse = await response.json();
    return this.parseResponse(data);
  }

  protected async *doStream(options: LLMRequestOptions): AsyncGenerator<LLMStreamChunk, void, unknown> {
    const request = this.buildRequest(options);
    request.stream = true;

    const response = await this.makeRequest(
      `${this.config.baseUrl || OLLAMA_API_URL}/api/chat`,
      {
        method: "POST",
        body: JSON.stringify(request),
      }
    );

    if (!response.ok) {
      const body = await response.text();
      throw this.parseErrorResponse(response.status, body);
    }

    if (!response.body) {
      throw this.createError("No response body", "NETWORK_ERROR");
    }

    const reader = response.body.getReader();
    const decoder = new TextDecoder();
    let buffer = "";
    let totalInputTokens = 0;
    let totalOutputTokens = 0;

    try {
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;

        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split("\n");
        buffer = lines.pop() || "";

        for (const line of lines) {
          if (!line.trim()) continue;

          try {
            const chunk: OllamaResponse = JSON.parse(line);
            
            if (chunk.message?.content) {
              yield { type: "text", content: chunk.message.content };
            }

            if (chunk.message?.tool_calls) {
              for (const tc of chunk.message.tool_calls) {
                yield {
                  type: "tool_call_start",
                  toolCall: {
                    id: tc.id || crypto.randomUUID(),
                    name: tc.function.name,
                  },
                };
                yield {
                  type: "tool_call_end",
                  toolCall: {
                    id: tc.id || crypto.randomUUID(),
                    name: tc.function.name,
                    arguments: tc.function.arguments,
                  },
                };
              }
            }

            if (chunk.prompt_eval_count) {
              totalInputTokens = chunk.prompt_eval_count;
            }
            if (chunk.eval_count) {
              totalOutputTokens = chunk.eval_count;
            }

            if (chunk.done) {
              yield {
                type: "usage",
                usage: {
                  inputTokens: totalInputTokens,
                  outputTokens: totalOutputTokens,
                  totalTokens: totalInputTokens + totalOutputTokens,
                },
              };
              yield { type: "done" };
            }
          } catch {
            // Skip invalid JSON
          }
        }
      }
    } finally {
      reader.releaseLock();
    }
  }

  private buildRequest(options: LLMRequestOptions): OllamaRequest {
    const messages = this.convertMessages(options.messages, options.systemPrompt);
    
    const request: OllamaRequest = {
      model: options.model,
      messages,
      stream: true,
      keep_alive: "5m",
    };

    const requestOptions: OllamaRequest["options"] = {};

    if (options.maxTokens) {
      requestOptions.num_predict = options.maxTokens;
    }

    if (options.temperature !== undefined) {
      requestOptions.temperature = options.temperature;
    }

    if (options.topP !== undefined) {
      requestOptions.top_p = options.topP;
    }

    if (options.stopSequences && options.stopSequences.length > 0) {
      requestOptions.stop = options.stopSequences;
    }

    if (Object.keys(requestOptions).length > 0) {
      request.options = requestOptions;
    }

    if (options.tools && options.tools.length > 0) {
      request.tools = this.convertTools(options.tools);
    }

    return request;
  }

  private convertMessages(messages: LLMMessage[], systemPrompt?: string): OllamaMessage[] {
    const result: OllamaMessage[] = [];

    if (systemPrompt) {
      result.push({ role: "system", content: systemPrompt });
    }

    for (const msg of messages) {
      if (msg.role === "tool") {
        result.push({
          role: "tool",
          content: msg.content,
          tool_name: msg.toolCallId, // Ollama uses tool_name for tool responses
        });
        continue;
      }

      const ollamaMsg: OllamaMessage = {
        role: msg.role as "user" | "assistant" | "system",
        content: msg.content,
      };

      if (msg.role === "assistant" && msg.toolCalls && msg.toolCalls.length > 0) {
        ollamaMsg.tool_calls = msg.toolCalls.map(tc => ({
          id: tc.id,
          function: {
            name: tc.name,
            arguments: tc.arguments,
          },
        }));
      }

      result.push(ollamaMsg);
    }

    return result;
  }

  private convertTools(tools: LLMToolDefinition[]): OllamaTool[] {
    return tools.map(tool => ({
      type: "function" as const,
      function: {
        name: tool.name,
        description: tool.description,
        parameters: {
          type: "object",
          properties: tool.inputSchema.properties,
          required: tool.inputSchema.required,
        },
      },
    }));
  }

  private parseResponse(data: OllamaResponse): LLMResponse {
    const message = data.message;
    
    const toolCalls: LLMToolCall[] = [];
    if (message.tool_calls) {
      for (const tc of message.tool_calls) {
        toolCalls.push({
          id: tc.id || crypto.randomUUID(),
          name: tc.function.name,
          arguments: tc.function.arguments,
        });
      }
    }

    const usage: LLMUsage = {
      inputTokens: data.prompt_eval_count || 0,
      outputTokens: data.eval_count || 0,
      totalTokens: (data.prompt_eval_count || 0) + (data.eval_count || 0),
    };

    let finishReason: LLMResponse["finishReason"] = "stop";
    if (data.done_reason === "tool_use" || toolCalls.length > 0) finishReason = "tool_use";
    else if (data.done_reason === "length") finishReason = "length";

    return {
      id: crypto.randomUUID(),
      content: message.content || "",
      role: "assistant",
      model: data.model,
      toolCalls: toolCalls.length > 0 ? toolCalls : undefined,
      usage,
      finishReason,
    };
  }

  async validateApiKey(): Promise<boolean> {
    // Ollama doesn't use API keys, just check if server is running
    try {
      const response = await this.makeRequest(
        `${this.config.baseUrl || OLLAMA_API_URL}/api/tags`,
        { method: "GET" }
      );
      return response.ok;
    } catch {
      return false;
    }
  }

  async isServerRunning(): Promise<boolean> {
    return this.validateApiKey();
  }
}
