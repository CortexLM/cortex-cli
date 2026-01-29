# Cortex GUI Comprehensive Feature Roadmap

## Analysis Summary: Cortex GUI vs Zed vs VSCode

**Date:** January 2026  
**Analysis Scope:** Feature comparison with Zed (217+ Rust crates) and VSCode (93+ workbench contributions)

---

## Current Cortex GUI State

### ✅ Existing Strengths

| Category | Components | Status |
|----------|------------|--------|
| **Core Editor** | CodeEditor (232KB), VimMode, MultiBuffer, MultiDiffEditor | ✅ Strong |
| **File Management** | FileExplorer (115KB), FileFinder, RecentProjects | ✅ Strong |
| **Debugging** | 27 files: BreakpointsView, VariablesView, CallStackView, MemoryView, DisassemblyView | ✅ Strong |
| **Terminal** | TerminalPanel (104KB), TerminalSuggest, TerminalStickyScroll | ✅ Strong |
| **Git Integration** | GitPanel, CommitGraph, InlineBlame, GitGutterDecorations | ✅ Strong |
| **Testing** | TestExplorer, CoverageView, TestDecorations | ✅ Good |
| **Tasks** | TasksPanel, ProblemMatcher, TaskRunner | ✅ Good |
| **AI Integration** | AgentPanel, InlineAssistant, EditPredictions (basic), PromptStore | ✅ Good |
| **Collaboration** | CollabPanel, CursorOverlay, ChannelsPanel | ⚠️ Basic |
| **Virtualization** | VirtualList (fixed/variable heights) | ⚠️ Basic |
| **Search** | ProjectSearch (106KB), SearchSidebar (67KB), SearchEditor | ✅ Good |
| **LSP** | LSPIntegration, LanguageTools, DiagnosticsPanel | ✅ Good |

### ❌ Critical Gaps vs Zed & VSCode

| Feature | Zed | VSCode | Cortex GUI |
|---------|-----|--------|------------|
| Rope data structure | ✅ 2248 lines | ✅ (Piece Table) | ❌ Missing |
| Sum tree for O(log n) ops | ✅ 1835 lines | ✅ (internal) | ❌ Missing |
| GPU-accelerated rendering | ✅ Metal/Vulkan | ❌ | ❌ Missing |
| View pooling/recycling | ✅ Advanced | ✅ Advanced | ⚠️ Basic |
| Edit predictions (AI) | ✅ 83K lines | ⚠️ Copilot | ⚠️ Basic (5KB) |
| Real-time CRDT collab | ✅ Full | ✅ Live Share | ⚠️ Basic |
| Incremental highlighting | ✅ Tree-sitter | ✅ TextMate/TS | ❌ Monaco-only |
| Async streaming LSP | ⚠️ Partial | ✅ Full | ⚠️ Basic |
| Which Key system | ✅ Full | ❌ | ✅ Basic |

---

## Feature Improvement Plan: 15 High-Impact Features

### 🔴 TIER 1: Performance Critical (P0)

---

### 1. 🌲 Rope Data Structure for Large File Handling

**Priority:** P0 - CRITICAL  
**Impact:** Extreme  
**Effort:** High  
**Files affected:** New module + CodeEditor integration

**Problem:**  
Monaco editor handles text internally, but for files with 50K+ lines, performance degrades significantly. Operations like undo/redo, search, and large insertions become sluggish.

**Solution:**  
Implement a rope data structure inspired by Zed's implementation (`/tmp/repos/zed/crates/rope/src/rope.rs` - 2248 lines). This provides O(log n) operations for insertions, deletions, and lookups.

**Implementation:**

```typescript
// src/lib/rope/Rope.ts
interface RopeChunk {
  text: string;
  byteLength: number;
  lineCount: number;
  charCount: number;
}

interface RopeNode {
  type: 'leaf' | 'branch';
  summary: RopeSummary;
  chunk?: RopeChunk;      // For leaf nodes
  left?: RopeNode;        // For branch nodes
  right?: RopeNode;       // For branch nodes
}

interface RopeSummary {
  bytes: number;
  lines: number;
  chars: number;
  longestLine: number;
}

export class Rope {
  private root: RopeNode;
  
  // O(log n) core operations
  insert(offset: number, text: string): void;
  delete(start: number, end: number): void;
  slice(start: number, end: number): string;
  
  // Position conversions (O(log n))
  lineToOffset(line: number): number;
  offsetToLine(offset: number): number;
  lineLength(line: number): number;
  
  // Undo/Redo support
  checkpoint(): RopeSnapshot;
  restore(snapshot: RopeSnapshot): void;
  
  // Iteration
  *chunks(): IterableIterator<string>;
  *lines(): IterableIterator<string>;
  
  // Integration with Monaco
  toTextModel(): monaco.editor.ITextModel;
  fromTextModel(model: monaco.editor.ITextModel): Rope;
}
```

**Files to create:**
- `src/lib/rope/Rope.ts`
- `src/lib/rope/RopeBuffer.ts`
- `src/lib/rope/RopeCursor.ts`
- `src/lib/rope/ChunkSplitter.ts`
- `src/lib/rope/index.ts`

**Integration:**
- Use for large file detection (>10K lines)
- Create adapter between Rope and Monaco's ITextModel
- Enable incremental undo/redo with minimal memory

---

### 2. 📜 Enhanced VirtualList with View Pooling & Recycling

**Priority:** P0 - CRITICAL  
**Impact:** High  
**Effort:** Medium  
**Files affected:** `src/components/ui/VirtualList.tsx`, all list consumers

**Problem:**  
Current VirtualList creates/destroys DOM nodes on scroll, causing GC pressure and jank. The current implementation lacks view recycling and advanced scroll anchoring.

**Solution:**  
Implement Zed-style view pooling with DOM node recycling, inspired by their `uniform_list` element (`/tmp/repos/zed/crates/gpui/src/elements/uniform_list.rs` - 854 lines).

**Implementation:**

```typescript
// src/components/ui/VirtualList.tsx - Enhanced

interface PooledVirtualListProps<T> {
  items: T[] | Accessor<T[]>;
  itemHeight: number | ((item: T, index: number) => number);
  height: string | number;
  overscan?: number;
  
  // NEW: View pooling (Zed-style)
  poolSize?: number;           // Default: 2x visible items
  recycleViews?: boolean;      // Enable view recycling
  
  // NEW: Scroll anchoring
  maintainScrollPosition?: boolean;
  scrollAnchor?: 'start' | 'end' | 'center';
  
  // NEW: Sticky items (for tree node headers)
  stickyIndices?: number[];
  
  // NEW: Progressive loading (infinite scroll)
  loadMoreThreshold?: number;
  onLoadMore?: () => Promise<T[]>;
  isLoading?: boolean;
  
  // NEW: Scroll-to strategies
  scrollToItem?: (index: number, strategy: 'top' | 'center' | 'bottom' | 'nearest') => void;
  
  // NEW: Keyboard navigation
  focusable?: boolean;
  onFocusedIndexChange?: (index: number) => void;
  
  children: (item: T, index: Accessor<number>, poolIndex: number) => JSX.Element;
}

// View pool for recycling DOM nodes
class ViewPool<T> {
  private available: HTMLElement[] = [];
  private inUse: Map<number, HTMLElement> = new Map();
  
  constructor(private maxSize: number) {}
  
  acquire(index: number): HTMLElement {
    if (this.available.length > 0) {
      const element = this.available.pop()!;
      this.inUse.set(index, element);
      return element;
    }
    const element = document.createElement('div');
    this.inUse.set(index, element);
    return element;
  }
  
  release(index: number): void {
    const element = this.inUse.get(index);
    if (element && this.available.length < this.maxSize) {
      this.inUse.delete(index);
      this.available.push(element);
    }
  }
  
  clear(): void {
    this.available = [];
    this.inUse.clear();
  }
}
```

**Components to enhance:**
- `src/components/ui/VirtualList.tsx` - Core implementation
- `src/components/FileExplorer.tsx` - File tree (115K+ items possible)
- `src/components/SearchSidebar.tsx` - Search results
- `src/components/git/CommitGraph.tsx` - Commit history
- `src/components/testing/TestExplorer.tsx` - Test tree
- `src/components/ai/MessageList.tsx` - Chat messages
- `src/components/TimelineView.tsx` - Timeline events

---

### 3. 🧮 Sum Tree for O(log n) Position Calculations

**Priority:** P0 - HIGH  
**Impact:** High  
**Effort:** High  
**Files affected:** New module + display map integration

**Problem:**  
Linear computation for line positions, fold regions, inlay hints, and decorations. For large files, this causes visible lag when scrolling or editing.

**Solution:**  
Implement Zed's `sum_tree` B-tree structure (`/tmp/repos/zed/crates/sum_tree/src/sum_tree.rs` - 1835 lines) for efficient aggregated dimension queries.

**Implementation:**

```typescript
// src/lib/sumTree/SumTree.ts

interface Summary {
  clone(): Summary;
  addSummary(other: Summary): void;
}

interface DisplaySummary extends Summary {
  lines: number;
  height: number;
  foldedLines: number;
  inlayHintCount: number;
}

type Dimension<S extends Summary> = (summary: S) => number;

class SumTree<T, S extends Summary> {
  private root: SumTreeNode<T, S> | null = null;
  
  // O(log n) core operations
  insert(index: number, item: T): void;
  delete(index: number): void;
  update(index: number, item: T): void;
  
  // Aggregate queries in O(log n)
  summary(start: number, end: number): S;
  
  // Find by cumulative dimension
  findByPosition<D extends Dimension<S>>(
    position: number, 
    dimension: D
  ): { index: number; offset: number };
  
  // Efficient cursor for traversal
  cursor(startIndex?: number): SumTreeCursor<T, S>;
}

// Usage example for display map
const displayTree = new SumTree<LineInfo, DisplaySummary>();
const { index: lineNumber } = displayTree.findByPosition(yPixels, s => s.height);
```

**Integration points:**
- Display map (line heights with folds)
- Minimap (compressed view)
- Scroll position calculation
- Inlay hint positioning
- Decoration rendering

---

### 🟡 TIER 2: AI & Intelligence (P1)

---

### 4. 🎯 Advanced Edit Predictions (Zed AI Feature)

**Priority:** P1 - HIGH  
**Impact:** Extreme  
**Effort:** High  
**Files affected:** `src/components/ai/EditPredictions.tsx` (currently 5KB → expand significantly)

**Problem:**  
Current EditPredictions component is basic (5KB). Zed has 83K lines dedicated to edit prediction with multi-cursor awareness, semantic context, and confidence scoring.

**Solution:**  
Implement Zed-style intelligent edit predictions that can predict entire edit patterns across multiple locations.

**Implementation:**

```typescript
// src/services/EditPrediction.ts

interface EditPrediction {
  id: string;
  ranges: Range[];              // Multiple ranges for multi-edit
  originalText: string[];
  predictedText: string[];
  confidence: number;           // 0-1 confidence score
  trigger: 'typing' | 'cursor_move' | 'selection' | 'refactor';
  
  // Context for the prediction
  context: {
    surroundingCode: string;
    recentEdits: TextEdit[];
    cursorHistory: Position[];
    semanticContext?: {
      symbolKind?: string;
      containingFunction?: string;
      imports?: string[];
      references?: Location[];
    };
  };
}

interface EditPredictionService {
  // Get predictions based on context
  getPredictions(
    document: TextDocument,
    position: Position,
    recentEdits: TextEdit[]
  ): Promise<EditPrediction[]>;
  
  // Accept prediction (full or partial)
  acceptPrediction(
    prediction: EditPrediction,
    options?: { 
      partial?: boolean;    // Accept first word/line only
      range?: Range;        // Accept specific range only
    }
  ): Promise<void>;
  
  // Reject with feedback for improvement
  rejectPrediction(
    prediction: EditPrediction,
    reason?: 'wrong' | 'irrelevant' | 'too_slow'
  ): void;
  
  // Configuration
  setProvider(provider: 'copilot' | 'supermaven' | 'custom'): void;
  setEnabled(enabled: boolean): void;
  setConfidenceThreshold(threshold: number): void;
}
```

**UI Components:**
- `src/components/ai/EditPredictionGhost.tsx` - Ghost text rendering
- `src/components/ai/EditPredictionWidget.tsx` - Accept/reject UI with shortcuts
- `src/services/EditPredictionContext.tsx` - React context for state

**Key features:**
1. Multi-edit pattern recognition (rename variables across file)
2. Semantic context awareness (function scope, imports)
3. Confidence scoring with visual indicators
4. Partial acceptance (word-by-word, line-by-line)
5. Learning from rejections

---

### 5. 🔀 True Multi-Buffer Editing (Zed Killer Feature)

**Priority:** P1 - HIGH  
**Impact:** High  
**Effort:** Medium  
**Files affected:** `src/components/editor/MultiBuffer.tsx` (currently 23KB → enhance)

**Problem:**  
Current MultiBuffer shows excerpts read-only style. Zed's multi-buffer allows direct editing across multiple files in a single scrollable view.

**Solution:**  
Implement Zed-style multi-buffer with direct editing, change synchronization, and expand-in-place.

**Implementation:**

```typescript
// src/components/editor/TrueMultiBuffer.tsx

interface BufferExcerpt {
  bufferId: string;
  path: string;
  range: Range;
  header: string;           // "src/App.tsx:25-50"
  collapsed: boolean;
  dirty: boolean;
  
  // For search results
  matchRanges?: Range[];
  contextBefore?: number;
  contextAfter?: number;
}

interface TrueMultiBufferProps {
  excerpts: BufferExcerpt[];
  mode: 'search-results' | 'references' | 'diagnostics' | 'custom';
  
  // Direct editing in multi-buffer
  editable: boolean;
  onExcerptEdit: (excerptId: string, edits: TextEdit[]) => void;
  onSaveAll: () => Promise<void>;
  
  // Navigation
  onExpandExcerpt: (excerptId: string, direction: 'up' | 'down') => void;
  onJumpToSource: (excerptId: string) => void;
  onCollapseExcerpt: (excerptId: string) => void;
  
  // Layout
  layout: 'vertical' | 'grid';
  maxHeight?: number;
  showMinimap?: boolean;
  
  // Sync
  syncWithMainEditor?: boolean;
}
```

**Use cases:**
- Search-and-replace across project with preview
- Find all references with inline editing
- Diagnostic errors with quick fixes
- Multi-file refactoring preview
- Code review (multiple diffs in one view)

---

### 6. ⚡ Async LSP with Streaming & Cancellation

**Priority:** P1 - HIGH  
**Impact:** High  
**Effort:** Medium  
**Files affected:** `src/components/editor/LSPIntegration.tsx` (50KB)

**Problem:**  
LSP requests can freeze the UI for expensive operations (find all references in large monorepos, workspace symbols). Current implementation lacks streaming and cancellation.

**Solution:**  
Implement VSCode-style streaming LSP with cancellation tokens and progressive UI updates.

**Implementation:**

```typescript
// src/services/lsp/AsyncLSPClient.ts

interface CancellationToken {
  isCancellationRequested: boolean;
  onCancellationRequested: Event<void>;
}

interface StreamingResult<T> {
  stream: AsyncIterable<T[]>;   // Partial results
  complete: Promise<T[]>;       // Final result
  cancel: () => void;           // Cancel operation
  progress: Accessor<number>;   // 0-100 progress
}

class AsyncLSPClient {
  // Streaming operations
  getReferences(
    params: ReferenceParams, 
    token?: CancellationToken
  ): StreamingResult<Location>;
  
  getCompletions(
    params: CompletionParams, 
    token?: CancellationToken
  ): StreamingResult<CompletionItem>;
  
  getWorkspaceSymbols(
    query: string, 
    token?: CancellationToken
  ): StreamingResult<SymbolInformation>;
  
  // Priority queue for requests
  private queue: PriorityQueue<LSPRequest>;
  
  // Debouncing for rapid changes
  private debounce(key: string, fn: () => Promise<void>, ms: number): void;
  
  // Request coalescing (merge duplicate requests)
  private coalesce<T>(key: string, request: () => Promise<T>): Promise<T>;
}

// Usage
const refs = lspClient.getReferences(params);
for await (const batch of refs.stream) {
  updateUI(batch);  // Progressive UI update
}
```

**Integration:**
- `src/components/ReferencesView.tsx` - Streaming results
- `src/components/ProjectSymbols.tsx` - Workspace symbols
- `src/components/editor/LSPIntegration.tsx` - Core LSP

---

### 🟢 TIER 3: Visual & UX (P2)

---

### 7. 🎨 GPU-Accelerated Minimap & Rendering

**Priority:** P2 - MEDIUM  
**Impact:** Medium  
**Effort:** High  
**Files affected:** `src/components/editor/MinimapDecorations.tsx`

**Problem:**  
Large files cause minimap rendering lag. Scrolling through 50K+ line files shows visible jank.

**Solution:**  
Use WebGL/WebGPU for GPU-accelerated minimap rendering.

**Implementation:**

```typescript
// src/lib/render/GPUMinimap.ts

interface GlyphAtlas {
  texture: WebGLTexture;
  glyphMap: Map<string, GlyphInfo>;
  
  getGlyph(char: string, style: TextStyle): GlyphInfo;
  upload(gl: WebGL2RenderingContext): void;
}

class GPUMinimapRenderer {
  private gl: WebGL2RenderingContext;
  private atlas: GlyphAtlas;
  private lineBuffer: WebGLBuffer;
  
  // Batch render all visible lines
  render(
    lines: string[],
    highlights: Highlight[],
    viewport: { startLine: number; endLine: number },
    decorations: Decoration[]
  ): void;
  
  // Smooth scrolling with GPU interpolation
  setScrollPosition(position: number, animate?: boolean): void;
  
  // Highlight regions (search matches, errors)
  setHighlightRegions(regions: HighlightRegion[]): void;
  
  // Dispose resources
  dispose(): void;
}
```

---

### 8. 👥 Real-Time CRDT Collaboration

**Priority:** P2 - MEDIUM  
**Impact:** High  
**Effort:** High  
**Files affected:** `src/components/collab/` directory

**Problem:**  
Current collab is basic (CursorOverlay, ParticipantsList). Missing real-time CRDT sync, presence awareness, and shared terminals.

**Solution:**  
Implement Zed-style peer-to-peer collaboration with CRDT (using Yjs) and presence.

**Implementation:**

```typescript
// src/services/collaboration/CollabSession.ts

interface CollabSession {
  id: string;
  host: Participant;
  participants: Participant[];
  worktrees: SharedWorktree[];
  channels: CollabChannel[];
}

interface Participant {
  id: string;
  name: string;
  avatar: string;
  cursor?: CursorState;
  selections?: Selection[];
  followedBy?: string[];  // Who's following this user
  audioEnabled?: boolean;
  videoEnabled?: boolean;
}

interface CursorState {
  path: string;
  position: Position;
  selection?: Range;
  timestamp: number;
}

// CRDT for conflict-free editing (using Yjs)
class CollaborativeBuffer {
  private yDoc: Y.Doc;
  private awareness: Awareness;
  
  applyRemoteOp(op: Operation): void;
  localEdit(edit: TextEdit): Operation;
  
  // Presence
  setCursor(cursor: CursorState): void;
  onRemoteCursor: Signal<CursorUpdate>;
  
  // Follow mode
  follow(participantId: string): void;
  unfollow(): void;
}
```

**New components:**
- `src/components/collab/ParticipantCursors.tsx`
- `src/components/collab/FollowIndicator.tsx`
- `src/components/collab/SharedTerminal.tsx`
- `src/services/collaboration/YjsProvider.ts`

---

### 9. 📝 Incremental Syntax Highlighting

**Priority:** P2 - MEDIUM  
**Impact:** Medium  
**Effort:** High  
**Files affected:** New module, CodeEditor integration

**Problem:**  
Monaco handles highlighting internally, but full re-highlighting on edit causes visible delay in large files (noticeable above 10K lines).

**Solution:**  
Implement Tree-sitter style incremental re-parsing using web-tree-sitter.

**Implementation:**

```typescript
// src/lib/syntax/IncrementalParser.ts

interface TreeEdit {
  startIndex: number;
  oldEndIndex: number;
  newEndIndex: number;
  startPosition: Point;
  oldEndPosition: Point;
  newEndPosition: Point;
}

interface SyntaxTree {
  rootNode: SyntaxNode;
  language: string;
  
  edit(edit: TreeEdit): void;
  getChangedRanges(other: SyntaxTree): Range[];
}

class IncrementalHighlighter {
  private trees: Map<string, SyntaxTree> = new Map();
  
  // Apply edit and get minimal highlight changes
  applyEdit(
    documentId: string,
    edit: TextEdit,
    newContent: string
  ): HighlightDelta;
  
  // Get highlights for range only
  getHighlights(
    documentId: string,
    range: Range
  ): Highlight[];
  
  // Batch highlight update
  updateHighlightsInRange(
    documentId: string,
    range: Range,
    callback: (highlights: Highlight[]) => void
  ): void;
}
```

---

### 10. 🧪 Test Explorer with Inline Coverage

**Priority:** P2 - MEDIUM  
**Impact:** Medium  
**Effort:** Medium  
**Files affected:** `src/components/testing/` directory

**Problem:**  
Current TestExplorer (55KB) and CoverageView (38KB) are separate. Missing inline coverage decorations in editor with hit counts.

**Solution:**  
Integrate VSCode-style inline coverage decorations with gutter indicators.

**Implementation:**

```typescript
// src/components/testing/InlineCoverage.tsx

interface CoverageLine {
  line: number;
  hits: number;
  branches?: {
    taken: number;
    total: number;
  };
  status: 'covered' | 'uncovered' | 'partial';
}

interface CoverageGutterProps {
  coverage: CoverageLine[];
  showHitCounts: boolean;
  highlightOnHover: boolean;
  
  // Filter
  showCovered: boolean;
  showUncovered: boolean;
  showPartial: boolean;
}

interface InlineTestResultProps {
  testId: string;
  status: 'passed' | 'failed' | 'skipped' | 'running';
  duration?: number;
  errorMessage?: string;
  
  // Quick actions
  onRun: () => void;
  onDebug: () => void;
  onShowOutput: () => void;
}
```

---

### 🔵 TIER 4: Workflow & Integration (P3)

---

### 11. 📊 Enhanced Problem Matchers

**Priority:** P3 - MEDIUM  
**Impact:** Medium  
**Effort:** Medium  
**Files affected:** `src/components/tasks/ProblemMatcher.tsx` (currently 23KB)

**Problem:**  
Current ProblemMatcher exists but needs more built-in patterns and auto-detection.

**Solution:**  
Add VSCode-compatible built-in problem matchers for common tools.

**Implementation:**

```typescript
// src/services/tasks/ProblemMatcherRegistry.ts

const BUILTIN_MATCHERS: Record<string, ProblemMatcher> = {
  '$tsc': {
    owner: 'typescript',
    pattern: {
      regexp: "^(.+)\\((\\d+),(\\d+)\\):\\s+(error|warning|info)\\s+TS(\\d+):\\s+(.+)$",
      file: 1, line: 2, column: 3, severity: 4, code: 5, message: 6
    },
    fileLocation: 'relative'
  },
  '$eslint-stylish': {
    owner: 'eslint',
    pattern: [
      { regexp: "^([^\\s].*)$", file: 1 },
      { regexp: "^\\s+(\\d+):(\\d+)\\s+(error|warning|info)\\s+(.+?)\\s+(.+)$", line: 1, column: 2, severity: 3, message: 4, code: 5, loop: true }
    ]
  },
  '$rustc': {
    owner: 'rust',
    pattern: {
      regexp: "^(error|warning)\\[E(\\d+)\\]:\\s+(.+)$",
      severity: 1, code: 2, message: 3
    }
  },
  '$gcc': { /* ... */ },
  '$go': { /* ... */ },
  '$python': { /* ... */ },
};

// Auto-detection based on task type
function detectProblemMatcher(taskCommand: string): ProblemMatcher | undefined;
```

---

### 12. 🧭 Enhanced Sticky Scroll

**Priority:** P3 - MEDIUM  
**Impact:** Medium  
**Effort:** Low  
**Files affected:** `src/components/editor/StickyScrollWidget.tsx` (24KB)

**Problem:**  
Current StickyScrollWidget exists but lacks VSCode features like line numbers and click-to-fold.

**Solution:**  
Add VSCode-style enhancements.

**Implementation:**

```typescript
// src/components/editor/StickyScrollWidget.tsx enhancements

interface StickyScrollConfig {
  maxLines: number;           // Max sticky headers (default: 5)
  showLineNumbers: boolean;   // Show line numbers
  foldOnClick: boolean;       // Click to fold/unfold
  scrollWithEditor: boolean;
  
  // VSCode features
  showBreadcrumbs: boolean;   // File path breadcrumb
  highlightOnHover: boolean;
  showIndentGuides: boolean;
}

interface StickyHeader {
  symbol: DocumentSymbol;
  range: Range;
  depth: number;              // Nesting level
  ancestors: DocumentSymbol[];
  
  // Rendering
  lineNumber: number;
  text: string;
  icon?: string;
}
```

---

### 13. ⌨️ Visual Keybinding Editor

**Priority:** P3 - LOW  
**Impact:** Medium  
**Effort:** Medium  
**Files affected:** New component

**Problem:**  
Users must edit JSON for keybindings. No visual editor for discovering and customizing shortcuts.

**Solution:**  
Implement VSCode-style visual keybinding editor with recording mode.

**Implementation:**

```typescript
// src/components/settings/KeybindingEditor.tsx

interface KeybindingRow {
  command: string;
  keybinding?: KeyCombo[];
  when?: string;              // When clause expression
  source: 'default' | 'user' | 'extension';
  conflicts?: Keybinding[];
}

interface KeybindingEditorProps {
  keybindings: KeybindingRow[];
  searchQuery: string;
  
  // Recording mode
  recordingFor?: string;      // Command being recorded
  onRecordComplete: (command: string, keys: KeyCombo[]) => void;
  
  // Actions
  onEdit: (keybinding: KeybindingRow) => void;
  onDelete: (keybinding: KeybindingRow) => void;
  onReset: (command: string) => void;
}

// Key recording component
function KeyRecorder(props: { onComplete: (keys: KeyCombo[]) => void });
```

---

### 14. 📈 Performance Profiler

**Priority:** P3 - LOW  
**Impact:** Medium  
**Effort:** Medium  
**Files affected:** New module

**Problem:**  
No built-in way to diagnose performance issues or slow operations.

**Solution:**  
Built-in performance profiler with flame graph visualization.

**Implementation:**

```typescript
// src/services/profiler/PerformanceProfiler.ts

interface ProfileSpan {
  name: string;
  category: 'rendering' | 'lsp' | 'extension' | 'io' | 'parsing';
  startTime: number;
  endTime: number;
  selfTime: number;
  metadata?: Record<string, unknown>;
  children: ProfileSpan[];
}

interface ProfileSession {
  id: string;
  startTime: number;
  spans: ProfileSpan[];
  
  metrics: {
    totalTime: number;
    byCategory: Record<string, number>;
    slowestSpans: ProfileSpan[];
  };
}

class PerformanceProfiler {
  startSession(options?: ProfileOptions): ProfileSession;
  endSession(): ProfileSession;
  
  span<T>(name: string, category: string, fn: () => T): T;
  asyncSpan<T>(name: string, category: string, fn: () => Promise<T>): Promise<T>;
  
  getStartupMetrics(): StartupMetrics;
  getMemoryUsage(): MemoryMetrics;
  getFrameRate(): number;
}

// UI Component
interface PerformancePanel {
  flamegraph: FlameGraphView;
  timeline: TimelineView;
  metrics: MetricsDashboard;
}
```

---

### 15. 🔐 Workspace Trust Integration

**Priority:** P3 - LOW  
**Impact:** Low  
**Effort:** Low  
**Files affected:** Existing `WorkspaceTrust*` components

**Problem:**  
WorkspaceTrustBanner and WorkspaceTrustEditor exist but aren't fully integrated with task/extension restrictions.

**Solution:**  
Complete the integration with task execution, extension loading, and terminal restrictions.

**Implementation:**

```typescript
// Complete existing integration

interface WorkspaceTrustRestrictions {
  // Tasks
  allowTaskExecution: boolean;
  allowedTaskTypes: string[];
  
  // Extensions
  allowExtensions: boolean;
  allowedExtensions: string[];
  
  // Terminal
  allowTerminalExecution: boolean;
  allowedShells: string[];
  
  // Debugging
  allowDebugging: boolean;
}

// Integrate with:
// - TaskRunner (check trust before running)
// - ExtensionHost (load restricted extensions)
// - TerminalPanel (show warning)
```

---

## Implementation Priority Matrix

| # | Feature | Impact | Effort | Priority | Est. Time |
|---|---------|--------|--------|----------|-----------|
| 1 | Rope Data Structure | 🔴 Extreme | High | **P0** | 2 weeks |
| 2 | VirtualList Pooling | 🔴 High | Medium | **P0** | 1 week |
| 3 | Sum Tree | 🔴 High | High | **P0** | 2 weeks |
| 4 | Edit Predictions | 🔴 Extreme | High | **P1** | 3 weeks |
| 5 | True Multi-Buffer | 🟡 High | Medium | **P1** | 2 weeks |
| 6 | Async LSP | 🟡 High | Medium | **P1** | 1.5 weeks |
| 7 | GPU Minimap | 🟡 Medium | High | **P2** | 2 weeks |
| 8 | CRDT Collab | 🟡 High | High | **P2** | 3 weeks |
| 9 | Incremental Highlighting | 🟡 Medium | High | **P2** | 2 weeks |
| 10 | Inline Coverage | 🟡 Medium | Medium | **P2** | 1 week |
| 11 | Problem Matchers | 🟢 Medium | Medium | **P3** | 1 week |
| 12 | Sticky Scroll+ | 🟢 Medium | Low | **P3** | 3 days |
| 13 | Keybinding Editor | 🟢 Medium | Medium | **P3** | 1 week |
| 14 | Performance Profiler | 🟢 Medium | Medium | **P3** | 1.5 weeks |
| 15 | Workspace Trust | 🟢 Low | Low | **P3** | 3 days |

---

## Quick Wins (Ship This Week)

These require minimal code changes for immediate impact:

1. **VirtualList overscan tuning** - Increase default from 3 to 5-8 items
2. **LSP request debouncing** - Add 100ms debounce to completions/hover
3. **Sticky Scroll line numbers** - Add line numbers to existing component
4. **Minimap throttling** - Throttle updates to 60fps max
5. **Search results count** - Show total count during search

---

## Estimated Timeline

| Phase | Duration | Features | Milestone |
|-------|----------|----------|-----------|
| **Phase 1** | 5 weeks | #1 Rope, #2 VirtualList, #3 Sum Tree | Core Performance |
| **Phase 2** | 3 weeks | #5 Multi-Buffer, #6 Async LSP | Editor Intelligence |
| **Phase 3** | 4 weeks | #4 Edit Predictions, #8 CRDT Collab | AI & Collaboration |
| **Phase 4** | 3 weeks | #7 GPU, #9 Incremental Highlighting | Visual Performance |
| **Phase 5** | 2 weeks | #10-15 Polish features | Feature Completion |

**Total estimated:** 17 weeks (4 months) for full implementation

---

## Conclusion

By implementing these 15 features, Cortex GUI will achieve:

1. **Performance parity with Zed** - Rope, Sum Tree, GPU rendering
2. **Feature parity with VSCode** - Problem matchers, Tasks, Workspace trust
3. **Superior AI capabilities** - Advanced edit predictions with multi-edit support
4. **Modern collaboration** - Real-time CRDT editing with presence

The combination of SolidJS's fine-grained reactivity, Tauri's Rust backend, and these optimizations will create a best-in-class AI-powered IDE.

---

## References

- Zed Source: `/tmp/repos/zed/crates/` (217 crates analyzed)
- VSCode Source: `/tmp/repos/vscode/src/vs/` (workbench contributions)
- Current Cortex GUI: `/workspace/repo/cortex-gui/src/` (100+ components)
- Previous Analysis: `FEATURE_IMPROVEMENT_PLAN.md`, `PERFORMANCE_FEATURE_ROADMAP.md`
