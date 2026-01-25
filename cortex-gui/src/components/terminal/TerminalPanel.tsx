import { createSignal, For, Show, type Component } from "solid-js";
import { Terminal, type TerminalAPI } from "./Terminal";
import { TerminalTabs, type TerminalTabData } from "./TerminalTabs";

/**
 * Internal terminal instance representation
 */
interface TerminalInstance {
  /** Unique identifier for the terminal */
  id: string;
  /** Display title for the terminal tab */
  title: string;
  /** Reference to the terminal API for external control */
  api: TerminalAPI | null;
}

/**
 * Maximum number of terminal instances allowed
 */
const MAX_TERMINALS = 10;

/**
 * Generates a unique terminal ID based on timestamp and counter
 */
let terminalCounter = 0;
const generateTerminalId = (): string => {
  terminalCounter += 1;
  return `term-${Date.now()}-${terminalCounter}`;
};

/**
 * Mock command handler for demonstration purposes
 * This will be replaced by actual PTY backend integration
 */
const handleMockCommand = (command: string, terminalApi: TerminalAPI | null): void => {
  if (!terminalApi) return;

  const trimmedCommand = command.trim();

  if (trimmedCommand === "") {
    terminalApi.write("\r\n$ ");
    return;
  }

  terminalApi.write("\r\n");

  switch (trimmedCommand.toLowerCase()) {
    case "help":
      terminalApi.writeln("\x1b[33mAvailable commands:\x1b[0m");
      terminalApi.writeln("  help     - Show this help message");
      terminalApi.writeln("  clear    - Clear the terminal");
      terminalApi.writeln("  date     - Show current date and time");
      terminalApi.writeln("  echo     - Echo text back");
      terminalApi.writeln("  version  - Show version information");
      break;

    case "clear":
      terminalApi.clear();
      break;

    case "date":
      terminalApi.writeln(new Date().toString());
      break;

    case "version":
      terminalApi.writeln("\x1b[36mCortex Terminal v0.1.0\x1b[0m");
      terminalApi.writeln("Mock shell - PTY backend not connected");
      break;

    default:
      if (trimmedCommand.startsWith("echo ")) {
        const text = trimmedCommand.slice(5);
        terminalApi.writeln(text);
      } else {
        terminalApi.writeln(`\x1b[31mCommand not found: ${trimmedCommand}\x1b[0m`);
        terminalApi.writeln("\x1b[90mType 'help' for available commands.\x1b[0m");
      }
  }

  terminalApi.write("$ ");
};

/**
 * TerminalPanel provides a container for managing multiple terminal instances.
 * Supports creating, switching between, and closing terminal tabs.
 */
export const TerminalPanel: Component = () => {
  const initialTerminal: TerminalInstance = {
    id: generateTerminalId(),
    title: "Terminal 1",
    api: null,
  };

  const [terminals, setTerminals] = createSignal<TerminalInstance[]>([initialTerminal]);
  const [activeTerminalId, setActiveTerminalId] = createSignal(initialTerminal.id);

  // Buffer for accumulating input characters per terminal
  const inputBuffers = new Map<string, string>();

  /**
   * Gets the current command buffer for a terminal
   */
  const getBuffer = (terminalId: string): string => {
    return inputBuffers.get(terminalId) ?? "";
  };

  /**
   * Sets the command buffer for a terminal
   */
  const setBuffer = (terminalId: string, value: string): void => {
    inputBuffers.set(terminalId, value);
  };

  /**
   * Gets the terminal instance by ID
   */
  const getTerminalById = (id: string): TerminalInstance | undefined => {
    return terminals().find((t) => t.id === id);
  };

  /**
   * Adds a new terminal instance
   */
  const addTerminal = (): void => {
    const currentTerminals = terminals();
    if (currentTerminals.length >= MAX_TERMINALS) {
      return;
    }

    const terminalNumber = currentTerminals.length + 1;
    const newTerminal: TerminalInstance = {
      id: generateTerminalId(),
      title: `Terminal ${terminalNumber}`,
      api: null,
    };

    setTerminals([...currentTerminals, newTerminal]);
    setActiveTerminalId(newTerminal.id);
  };

  /**
   * Closes a terminal instance by ID
   */
  const closeTerminal = (id: string): void => {
    const currentTerminals = terminals();

    // Prevent closing the last terminal
    if (currentTerminals.length <= 1) {
      return;
    }

    const closingIndex = currentTerminals.findIndex((t) => t.id === id);
    if (closingIndex === -1) {
      return;
    }

    // Clean up input buffer
    inputBuffers.delete(id);

    const newTerminals = currentTerminals.filter((t) => t.id !== id);
    setTerminals(newTerminals);

    // If closing the active terminal, switch to adjacent one
    if (activeTerminalId() === id) {
      // Prefer the terminal to the left, or the first one if closing the first
      const newActiveIndex = Math.max(0, closingIndex - 1);
      const newActiveTerminal = newTerminals[newActiveIndex];
      if (newActiveTerminal) {
        setActiveTerminalId(newActiveTerminal.id);
      }
    }
  };

  /**
   * Handles terminal API reference callback
   */
  const handleTerminalRef = (terminalId: string, api: TerminalAPI): void => {
    setTerminals((prev) => prev.map((t) => (t.id === terminalId ? { ...t, api } : t)));
  };

  /**
   * Handles user input from terminal
   */
  const handleTerminalData = (terminalId: string, data: string): void => {
    const terminal = getTerminalById(terminalId);
    if (!terminal?.api) return;

    for (const char of data) {
      const charCode = char.charCodeAt(0);

      if (charCode === 13) {
        // Enter key - execute command
        const command = getBuffer(terminalId);
        setBuffer(terminalId, "");
        handleMockCommand(command, terminal.api);
      } else if (charCode === 127 || charCode === 8) {
        // Backspace - remove last character
        const currentBuffer = getBuffer(terminalId);
        if (currentBuffer.length > 0) {
          setBuffer(terminalId, currentBuffer.slice(0, -1));
          terminal.api.write("\b \b");
        }
      } else if (charCode === 3) {
        // Ctrl+C - cancel current input
        setBuffer(terminalId, "");
        terminal.api.write("^C\r\n$ ");
      } else if (charCode === 12) {
        // Ctrl+L - clear screen
        setBuffer(terminalId, "");
        terminal.api.clear();
        terminal.api.write("$ ");
      } else if (charCode >= 32) {
        // Printable characters - add to buffer and echo
        const currentBuffer = getBuffer(terminalId);
        setBuffer(terminalId, currentBuffer + char);
        terminal.api.write(char);
      }
    }
  };

  /**
   * Converts internal terminal instances to tab data for display
   */
  const getTabData = (): TerminalTabData[] => {
    return terminals().map((t) => ({ id: t.id, title: t.title }));
  };

  return (
    <div class="flex h-full flex-col bg-background">
      <TerminalTabs
        terminals={getTabData()}
        activeId={activeTerminalId()}
        onSelect={setActiveTerminalId}
        onClose={closeTerminal}
        onAdd={addTerminal}
      />
      <div class="flex-1 overflow-hidden relative">
        <For each={terminals()}>
          {(term) => (
            <div
              id={`terminal-panel-${term.id}`}
              role="tabpanel"
              aria-labelledby={`terminal-tab-${term.id}`}
              class="absolute inset-0"
              classList={{
                hidden: term.id !== activeTerminalId(),
              }}
            >
              <Show when={term.id === activeTerminalId()}>
                <Terminal
                  id={term.id}
                  onData={(data) => handleTerminalData(term.id, data)}
                  ref={(api) => handleTerminalRef(term.id, api)}
                />
              </Show>
            </div>
          )}
        </For>
      </div>
    </div>
  );
};
