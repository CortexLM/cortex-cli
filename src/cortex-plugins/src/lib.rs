//! # Cortex Plugin System
//!
//! A complete WASM-based plugin system for Cortex CLI that allows users to extend
//! functionality through custom plugins.
//!
//! ## Features
//!
//! - **WASM Runtime**: Plugins run in isolated WebAssembly sandboxes for security
//! - **Hook System**: Intercept and modify tool execution, chat messages, permissions
//! - **Custom Commands**: Add new slash commands to the CLI
//! - **Event Bus**: Subscribe to system events (session start/end, tool execution, etc.)
//! - **Configuration**: Plugins can define and access their own configuration
//! - **Hot Reload**: Development mode supports automatic plugin reloading
//!
//! ## Plugin Structure
//!
//! Plugins are distributed as WASM modules with a manifest file:
//!
//! ```text
//! my-plugin/
//! ├── plugin.toml      # Plugin manifest
//! ├── plugin.wasm      # Compiled WASM module
//! └── README.md        # Optional documentation
//! ```
//!
//! ## Example
//!
//! ```rust,ignore
//! use cortex_plugins::{PluginManager, PluginConfig};
//!
//! #[tokio::main]
//! async fn main() -> anyhow::Result<()> {
//!     // Create plugin manager
//!     let config = PluginConfig::default();
//!     let manager = PluginManager::new(config).await?;
//!
//!     // Discover and load plugins
//!     manager.discover_and_load().await?;
//!
//!     // List installed plugins
//!     for plugin in manager.list_plugins().await {
//!         println!("{}: {}", plugin.info.name, plugin.info.version);
//!     }
//!
//!     Ok(())
//! }
//! ```

pub mod api;
pub mod commands;
pub mod config;
pub mod error;
pub mod events;
pub mod hooks;
pub mod loader;
pub mod manager;
pub mod manifest;
pub mod plugin;
pub mod registry;
pub mod runtime;
pub mod sdk;

// Re-exports for convenience
pub use api::{PluginApi, PluginContext, PluginHostFunctions};
pub use commands::{PluginCommand, PluginCommandArg, PluginCommandRegistry};
pub use config::PluginConfig;
pub use error::{PluginError, Result};
pub use events::{Event, EventBus, EventHandler, EventSubscription};

// Hook system re-exports
pub use hooks::{
    // Prompt/AI hooks
    AiResponseAfterHook,
    AiResponseAfterInput,
    AiResponseAfterOutput,
    AiResponseBeforeHook,
    AiResponseBeforeInput,
    AiResponseBeforeOutput,
    AiResponseStreamHook,
    AiResponseStreamInput,
    AiResponseStreamOutput,
    // Chat hooks
    ChatMessageHook,
    ChatMessageInput,
    ChatMessageOutput,
    // Clipboard hooks
    ClipboardCopyHook,
    ClipboardCopyInput,
    ClipboardCopyOutput,
    ClipboardPasteHook,
    ClipboardPasteInput,
    ClipboardPasteOutput,
    ClipboardSource,
    // Command hooks
    CommandExecuteAfterHook,
    CommandExecuteAfterInput,
    CommandExecuteAfterOutput,
    CommandExecuteBeforeHook,
    CommandExecuteBeforeInput,
    CommandExecuteBeforeOutput,
    // Config hooks
    ConfigChangeAction,
    ConfigChangeSource,
    ConfigChangedHook,
    ConfigChangedInput,
    ConfigChangedOutput,
    ContextDocument,
    ContextDocumentType,
    // Error hooks
    ErrorHandleHook,
    ErrorHandleInput,
    ErrorHandleOutput,
    ErrorRecovery,
    ErrorSource,
    // File operation hooks
    FileOperation,
    FileOperationAfterHook,
    FileOperationAfterInput,
    FileOperationAfterOutput,
    FileOperationBeforeHook,
    FileOperationBeforeInput,
    FileOperationBeforeOutput,
    FilePostAction,
    // Focus hooks
    FocusAction,
    FocusChangeHook,
    FocusChangeInput,
    FocusChangeOutput,
    // Core hook types
    HookDispatcher,
    HookPriority,
    HookRegistry,
    HookResult,
    // Input hooks
    InputAction,
    InputInterceptHook,
    InputInterceptInput,
    InputInterceptOutput,
    InputSuggestion,
    MessagePart,
    // Permission hooks
    PermissionAskHook,
    PermissionAskInput,
    PermissionAskOutput,
    PermissionDecision,
    // Workspace hooks
    ProjectType,
    PromptInjectHook,
    PromptInjectInput,
    PromptInjectOutput,
    QuickPickItem,
    // Session hooks
    SessionEndAction,
    SessionEndHook,
    SessionEndInput,
    SessionEndOutput,
    SessionStartHook,
    SessionStartInput,
    SessionStartOutput,
    SuggestionKind,
    TokenUsage,
    // Tool hooks
    ToolExecuteAfterHook,
    ToolExecuteAfterInput,
    ToolExecuteAfterOutput,
    ToolExecuteBeforeHook,
    ToolExecuteBeforeInput,
    ToolExecuteBeforeOutput,
    // UI hooks - Basic
    UiComponent,
    UiRenderHook,
    UiRenderInput,
    UiRenderOutput,
    UiWidget,
    // UI hooks - Advanced
    UiRegion,
    Color,
    BorderStyle,
    TextStyle,
    WidgetStyle,
    WidgetSize,
    WidgetConstraints,
    KeyModifier,
    KeyBinding,
    KeyBindingResult,
    KeyBindingHook,
    KeyBindingInput,
    KeyBindingOutput,
    ThemeColors,
    ThemeOverride,
    ThemeOverrideHook,
    ThemeOverrideInput,
    ThemeOverrideOutput,
    WidgetRegisterHook,
    WidgetRegisterInput,
    WidgetRegisterOutput,
    LayoutDirection,
    LayoutPanel,
    LayoutConfig,
    LayoutCustomizeHook,
    LayoutCustomizeInput,
    LayoutCustomizeOutput,
    ModalLayer,
    ModalDefinition,
    ModalInjectHook,
    ModalInjectInput,
    ModalInjectOutput,
    ToastLevel,
    ToastDefinition,
    ToastShowHook,
    ToastShowInput,
    ToastShowOutput,
    // TUI event hooks
    TuiEvent,
    ScrollDirection,
    MouseEventType,
    MouseButton,
    TuiEventFilter,
    TuiEventSubscribeHook,
    TuiEventSubscribeInput,
    TuiEventSubscribeOutput,
    TuiEventDispatchHook,
    TuiEventDispatchInput,
    TuiEventDispatchOutput,
    CustomEventEmitHook,
    CustomEventEmitInput,
    CustomEventEmitOutput,
    InterceptMode,
    EventInterceptHook,
    EventInterceptInput,
    EventInterceptOutput,
    AnimationFrameHook,
    AnimationFrameInput,
    AnimationFrameOutput,
    // Workspace hooks
    WorkspaceChangedHook,
    WorkspaceChangedInput,
    WorkspaceChangedOutput,
    // Completion hooks
    CompletionKind,
    CompletionItem,
    CompletionContext,
    CompletionProvider,
    CompletionProviderRegisterHook,
    CompletionProviderRegisterInput,
    CompletionProviderRegisterOutput,
    CompletionRequestHook,
    CompletionRequestInput,
    CompletionRequestOutput,
    CompletionResolveHook,
    CompletionResolveInput,
    CompletionResolveOutput,
    ArgumentDefinition,
    ArgumentCompletionHook,
    ArgumentCompletionInput,
    ArgumentCompletionOutput,
};

// SDK re-exports
pub use sdk::{
    generate_manifest, generate_rust_code, generate_cargo_toml,
    generate_hot_reload_config, generate_typescript_code, generate_test_utils,
    generate_advanced_rust_code, HotReloadConfig, PluginDev,
    MANIFEST_TEMPLATE, RUST_TEMPLATE, CARGO_TEMPLATE,
    TYPESCRIPT_TEMPLATE, TSCONFIG_TEMPLATE, HOT_RELOAD_CONFIG,
    TEST_UTILS_TEMPLATE, RUST_ADVANCED_TEMPLATE,
};

pub use loader::PluginLoader;
pub use manager::PluginManager;
pub use manifest::{
    HookType, PluginCapability, PluginCommandManifest, PluginDependency, PluginHookManifest,
    PluginManifest, PluginPermission,
};
pub use plugin::{Plugin, PluginInfo, PluginState, PluginStatus};
pub use registry::PluginRegistry;
pub use runtime::{WasmPlugin, WasmRuntime};

/// Plugin system version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Default plugin directory name
pub const PLUGIN_DIR: &str = "plugins";

/// Plugin manifest filename
pub const MANIFEST_FILE: &str = "plugin.toml";

/// Compiled WASM module filename
pub const WASM_FILE: &str = "plugin.wasm";
