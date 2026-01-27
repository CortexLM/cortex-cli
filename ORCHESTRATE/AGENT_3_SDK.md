# AGENT_3: SDK TypeScript/Python

## Mission

Créer un SDK programmatique TypeScript pour intégrer Cortex dans des applications custom, scripts d'automation, et pipelines CI/CD.

## Contexte

**Priorité:** 🔴 Critique  
**Effort estimé:** 8-10 jours développeur  
**Présent dans:** Codex (TypeScript SDK)

## État Actuel dans cortex-cli

### Ce qui existe déjà ✅

- `cortex-app-server/` - Serveur HTTP/WebSocket
- `cortex-protocol/` - Types de protocole
- `cortex-cli/src/exec_cmd.rs` - Mode non-interactif

### Ce qui manque ❌

- Package npm @cortex/sdk
- API TypeScript pour créer threads
- Streaming de réponses
- Documentation et exemples

## Objectifs Spécifiques

### 1. Structure du Package

```
cortex-sdk-ts/
├── package.json
├── tsconfig.json
├── src/
│   ├── index.ts           # Exports principaux
│   ├── client.ts          # CortexClient
│   ├── thread.ts          # Thread management
│   ├── streaming.ts       # Streaming responses
│   ├── tools.ts           # Tool definitions
│   ├── types.ts           # Types TypeScript
│   └── errors.ts          # Error classes
├── examples/
│   ├── basic.ts
│   ├── streaming.ts
│   └── ci-cd.ts
└── README.md
```

### 2. Client Principal

```typescript
// src/client.ts

export interface CortexConfig {
  apiKey?: string;
  baseUrl?: string;
  timeout?: number;
  maxRetries?: number;
}

export class CortexClient {
  private config: CortexConfig;
  private ws: WebSocket | null = null;

  constructor(config: CortexConfig = {}) {
    this.config = {
      apiKey: config.apiKey || process.env.CORTEX_API_KEY,
      baseUrl: config.baseUrl || 'http://localhost:8080',
      timeout: config.timeout || 30000,
      maxRetries: config.maxRetries || 3,
    };
  }

  /**
   * Crée un nouveau thread de conversation
   */
  async createThread(options?: ThreadOptions): Promise<Thread> {
    const response = await this.post('/threads', options);
    return new Thread(this, response.id, response);
  }

  /**
   * Récupère un thread existant
   */
  async getThread(id: string): Promise<Thread> {
    const response = await this.get(`/threads/${id}`);
    return new Thread(this, id, response);
  }

  /**
   * Liste tous les threads
   */
  async listThreads(options?: ListOptions): Promise<Thread[]> {
    const response = await this.get('/threads', options);
    return response.threads.map((t: any) => new Thread(this, t.id, t));
  }

  /**
   * Exécute un prompt one-shot (sans thread)
   */
  async run(prompt: string, options?: RunOptions): Promise<RunResult> {
    const thread = await this.createThread();
    const result = await thread.run(prompt, options);
    return result;
  }

  /**
   * Exécute un prompt avec streaming
   */
  async *runStream(prompt: string, options?: RunOptions): AsyncGenerator<StreamEvent> {
    const thread = await this.createThread();
    yield* thread.runStream(prompt, options);
  }
}
```

### 3. Thread Class

```typescript
// src/thread.ts

export interface ThreadOptions {
  model?: string;
  systemPrompt?: string;
  tools?: ToolDefinition[];
  maxTokens?: number;
}

export interface RunOptions {
  timeout?: number;
  onToolCall?: (call: ToolCall) => Promise<any>;
}

export class Thread {
  readonly id: string;
  private client: CortexClient;
  private messages: Message[] = [];

  constructor(client: CortexClient, id: string, data: any) {
    this.client = client;
    this.id = id;
    this.messages = data.messages || [];
  }

  /**
   * Envoie un message et attend la réponse complète
   */
  async run(prompt: string, options?: RunOptions): Promise<RunResult> {
    const events: StreamEvent[] = [];
    for await (const event of this.runStream(prompt, options)) {
      events.push(event);
    }
    
    const lastMessage = events.find(e => e.type === 'message_complete');
    return {
      content: lastMessage?.content || '',
      toolCalls: events.filter(e => e.type === 'tool_call'),
      usage: events.find(e => e.type === 'usage')?.data,
    };
  }

  /**
   * Envoie un message avec streaming
   */
  async *runStream(prompt: string, options?: RunOptions): AsyncGenerator<StreamEvent> {
    const ws = await this.client.connectWebSocket(`/threads/${this.id}/run`);
    
    ws.send(JSON.stringify({
      type: 'run',
      prompt,
      options,
    }));

    for await (const message of this.readMessages(ws)) {
      const event = JSON.parse(message) as StreamEvent;
      
      // Handle tool calls
      if (event.type === 'tool_call' && options?.onToolCall) {
        const result = await options.onToolCall(event.data);
        ws.send(JSON.stringify({
          type: 'tool_result',
          callId: event.data.id,
          result,
        }));
      }
      
      yield event;
      
      if (event.type === 'done' || event.type === 'error') {
        break;
      }
    }
    
    ws.close();
  }

  /**
   * Annule l'exécution en cours
   */
  async cancel(): Promise<void> {
    await this.client.post(`/threads/${this.id}/cancel`);
  }

  /**
   * Supprime le thread
   */
  async delete(): Promise<void> {
    await this.client.delete(`/threads/${this.id}`);
  }
}
```

### 4. Streaming Events

```typescript
// src/streaming.ts

export type StreamEvent =
  | { type: 'text_delta'; content: string }
  | { type: 'tool_call'; data: ToolCall }
  | { type: 'tool_result'; callId: string; result: any }
  | { type: 'thinking'; content: string }
  | { type: 'message_complete'; content: string }
  | { type: 'usage'; data: UsageData }
  | { type: 'done' }
  | { type: 'error'; error: string };

export interface ToolCall {
  id: string;
  name: string;
  arguments: Record<string, any>;
}

export interface UsageData {
  promptTokens: number;
  completionTokens: number;
  totalTokens: number;
}
```

### 5. Types

```typescript
// src/types.ts

export interface Message {
  role: 'user' | 'assistant' | 'system';
  content: string;
  toolCalls?: ToolCall[];
  toolResults?: ToolResult[];
}

export interface ToolDefinition {
  name: string;
  description: string;
  parameters: JsonSchema;
}

export interface RunResult {
  content: string;
  toolCalls: StreamEvent[];
  usage?: UsageData;
}
```

### 6. Exemples

```typescript
// examples/basic.ts

import { CortexClient } from '@cortex/sdk';

async function main() {
  const cortex = new CortexClient({
    apiKey: process.env.CORTEX_API_KEY,
  });

  // One-shot execution
  const result = await cortex.run('List the files in the current directory');
  console.log(result.content);
}

// examples/streaming.ts

import { CortexClient } from '@cortex/sdk';

async function main() {
  const cortex = new CortexClient();

  for await (const event of cortex.runStream('Explain this codebase')) {
    if (event.type === 'text_delta') {
      process.stdout.write(event.content);
    } else if (event.type === 'thinking') {
      console.log('\n[Thinking...]');
    }
  }
}

// examples/ci-cd.ts

import { CortexClient } from '@cortex/sdk';

async function codeReview(prUrl: string) {
  const cortex = new CortexClient();
  
  const result = await cortex.run(`
    Review this PR and provide feedback:
    ${prUrl}
    
    Focus on:
    - Security issues
    - Performance concerns
    - Code quality
  `);
  
  return {
    review: result.content,
    passed: !result.content.includes('[P0]'),
  };
}
```

### 7. Package.json

```json
{
  "name": "@cortex/sdk",
  "version": "0.1.0",
  "description": "Official Cortex CLI SDK for TypeScript/JavaScript",
  "main": "dist/index.js",
  "types": "dist/index.d.ts",
  "scripts": {
    "build": "tsc",
    "test": "jest",
    "lint": "eslint src/",
    "prepublishOnly": "npm run build"
  },
  "keywords": ["cortex", "ai", "cli", "sdk", "agent"],
  "author": "Cortex Team",
  "license": "MIT",
  "dependencies": {
    "ws": "^8.0.0"
  },
  "devDependencies": {
    "@types/node": "^20.0.0",
    "@types/ws": "^8.0.0",
    "typescript": "^5.0.0",
    "jest": "^29.0.0",
    "@types/jest": "^29.0.0",
    "ts-jest": "^29.0.0"
  }
}
```

## Fichiers à Créer

```
cortex-sdk-ts/
├── package.json
├── tsconfig.json
├── .npmignore
├── src/
│   ├── index.ts
│   ├── client.ts
│   ├── thread.ts
│   ├── streaming.ts
│   ├── tools.ts
│   ├── types.ts
│   └── errors.ts
├── tests/
│   ├── client.test.ts
│   └── thread.test.ts
├── examples/
│   ├── basic.ts
│   ├── streaming.ts
│   └── ci-cd.ts
└── README.md
```

## Tests Requis

```typescript
// tests/client.test.ts

describe('CortexClient', () => {
  it('creates a new thread', async () => {
    const client = new CortexClient({ baseUrl: 'http://localhost:8080' });
    const thread = await client.createThread();
    expect(thread.id).toBeDefined();
  });

  it('runs a prompt', async () => {
    const client = new CortexClient();
    const result = await client.run('Say hello');
    expect(result.content).toContain('hello');
  });

  it('streams responses', async () => {
    const client = new CortexClient();
    const events: StreamEvent[] = [];
    
    for await (const event of client.runStream('Count to 5')) {
      events.push(event);
    }
    
    expect(events.some(e => e.type === 'text_delta')).toBe(true);
    expect(events.some(e => e.type === 'done')).toBe(true);
  });
});
```

## Documentation

Le README.md doit inclure:
- Installation (`npm install @cortex/sdk`)
- Configuration (API key, base URL)
- Quick start
- API reference
- Exemples
- CI/CD integration guide

## Critères de Succès

- [ ] Package npm publiable
- [ ] Types TypeScript complets
- [ ] Streaming fonctionne
- [ ] Tool calls supportés
- [ ] Exemples fonctionnels
- [ ] Tests passent
- [ ] Documentation complète

## Estimation

| Tâche | Durée |
|-------|-------|
| Structure et types | 1 jour |
| CortexClient | 2 jours |
| Thread et streaming | 2 jours |
| Tool calls | 1.5 jours |
| Tests | 1.5 jours |
| Documentation et exemples | 2 jours |
| **Total** | **10 jours** |

---

*Agent autonome - Pas de dépendance externe*
