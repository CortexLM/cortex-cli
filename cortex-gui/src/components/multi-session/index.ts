/**
 * Multi-Session Components - Barrel exports
 *
 * Provides UI components for managing multiple chat sessions including:
 * - Tab-based navigation between sessions
 * - Session forking capabilities
 * - Undo/redo controls
 * - Context window compaction
 */

// Tab navigation components
export { ChatTabs } from "./ChatTabs";
export { TabItem, type ChatTab } from "./TabItem";

// Session management dialogs
export { ForkDialog, type ForkableMessage } from "./ForkDialog";
export { CompactionDialog } from "./CompactionDialog";

// Edit controls
export { UndoRedo } from "./UndoRedo";
