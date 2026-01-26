# SDK: Fonctionnalites Manquantes

## Comparaison des SDKs

| SDK | Codex | Cortex |
|-----|-------|--------|
| **TypeScript** | ✅ Complet | ❌ ABSENT |
| **Python** | ❌ | ❌ |
| **Neovim** | ❌ | ✅ |
| **Zed** | ❌ | ✅ |
| **JetBrains** | ❌ | ✅ |
| **VS Code** | Via TypeScript | ❌ |

## SDK TypeScript Manquant ❌ CRITIQUE

### Ce que Codex Offre

```typescript
// Installation
npm install @openai/codex-sdk

// Usage basique
import { Codex } from "@openai/codex-sdk";

const codex = new Codex({ apiKey: process.env.OPENAI_API_KEY });
const thread = codex.startThread({ model: "o4-mini" });

// Execution bufferisee
const turn = await thread.run("Fix the bug in main.ts");
console.log(turn.finalResponse);

// Streaming
const { events } = await thread.runStreamed("Explain this code");
for await (const event of events) {
    if (event.type === "item.completed") {
        console.log(event.item);
    }
}

// Structured output
const result = await thread.run("Summarize", {
    outputSchema: {
        type: "object",
        properties: { summary: { type: "string" } },
        required: ["summary"]
    }
});
```

### Classes et Types

```typescript
// Classes principales
class Codex {
    startThread(options?: ThreadOptions): Thread;
    resumeThread(id: string, options?: ThreadOptions): Thread;
}

class Thread {
    readonly id: string | null;
    run(input: Input, options?: TurnOptions): Promise<Turn>;
    runStreamed(input: Input, options?: TurnOptions): Promise<StreamedTurn>;
}

// Types d'evenements
type ThreadEvent =
    | ThreadStartedEvent
    | TurnStartedEvent
    | TurnCompletedEvent
    | TurnFailedEvent
    | ItemStartedEvent
    | ItemUpdatedEvent
    | ItemCompletedEvent
    | ThreadErrorEvent;

// Types d'items
type ThreadItem =
    | AgentMessageItem
    | CommandExecutionItem
    | FileChangeItem
    | McpToolCallItem
    | WebSearchItem
    | ReasoningItem
    | TodoListItem
    | ErrorItem;
```

### Implementation Requise pour Cortex

```typescript
// cortex-sdk/src/cortex.ts
export class Cortex {
    private executablePath: string;
    private env: Record<string, string>;

    constructor(options?: CortexOptions) {
        this.executablePath = options?.cortexPathOverride ?? findCortexPath();
        this.env = options?.env ?? process.env;
    }

    startThread(options?: ThreadOptions): Thread {
        return new Thread(this.executablePath, this.env, options);
    }

    resumeThread(id: string, options?: ThreadOptions): Thread {
        return new Thread(this.executablePath, this.env, options, id);
    }
}

// cortex-sdk/src/thread.ts
export class Thread {
    async *runStreamed(input: string): AsyncGenerator<ThreadEvent> {
        const child = spawn(this.executablePath, [
            "exec", "--json",
            "--model", this.options.model ?? "gpt-4",
            input
        ], { env: this.env });

        child.stdin.end();

        const rl = readline.createInterface({ input: child.stdout });
        for await (const line of rl) {
            yield JSON.parse(line) as ThreadEvent;
        }
    }

    async run(input: string): Promise<Turn> {
        const items: ThreadItem[] = [];
        for await (const event of this.runStreamed(input)) {
            if (event.type === "item.completed") {
                items.push(event.item);
            }
        }
        return {
            items,
            finalResponse: items.find(i => i.type === "agent_message")?.text ?? "",
        };
    }
}
```

### Structure du Package

```
cortex-sdk/
├── package.json
│   {
│     "name": "@cortexlm/sdk",
│     "main": "dist/index.js",
│     "types": "dist/index.d.ts",
│     "dependencies": {
│       "zod": "^3.x"
│     }
│   }
├── src/
│   ├── index.ts        # Exports publics
│   ├── cortex.ts       # Classe principale
│   ├── thread.ts       # Gestion threads
│   ├── events.ts       # Types d'evenements
│   ├── items.ts        # Types d'items
│   ├── exec.ts         # Process wrapper
│   └── options.ts      # Types d'options
├── vendor/             # Binaires precompiles
│   ├── x86_64-unknown-linux-musl/
│   ├── aarch64-apple-darwin/
│   └── ...
└── tests/
```

## Avantages Cortex (SDKs Editeurs)

### Neovim SDK
- Chat interactif
- Code actions (Explain, Fix, Refactor)
- Telescope integration
- Streaming SSE

### Zed SDK
- Slash commands
- Model selection (@gpt-4)
- Context Server MCP
- LSP integration

### JetBrains SDK
- Chat UI
- Code actions
- Conversations multiples
- StateFlow reactive

## Priorite d'Implementation

| SDK | Priorite | Effort | Impact |
|-----|----------|--------|--------|
| TypeScript | **CRITIQUE** | Eleve | Ecosystem JS/TS |
| Python | Moyenne | Moyen | Data science |
| VS Code Extension | Haute | Eleve | Adoption |

## Distribution NPM Manquante

Cortex devrait aussi avoir un package NPM pour distribution facile:

```json
// package.json
{
    "name": "@cortexlm/cortex",
    "bin": { "cortex": "bin/cortex.js" },
    "files": ["bin", "vendor"],
    "scripts": {
        "postinstall": "node scripts/install-binary.js"
    }
}
```

Cela permettrait:
- `npm install -g @cortexlm/cortex`
- `npx @cortexlm/cortex "query"`
- Integration CI/CD facile
