# Session with Messages

**Category:** views

**Description:** Session view with user and assistant messages

**Tags:** session, messages, conversation

**Terminal Size:** 120x40

## Screenshot

```
┌ Session with Messages ───────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                      │
│╭─────────────────────────────────────────────────────────────────────────────╮                                       │
││ Session: Project Analysis                                        v0.1.0    │                                        │
│├─────────────────────────────────────────────────────────────────────────────┤                                       │
││                                                                             │                                       │
││ > How do I add a new command to the TUI?                                    │                                       │
││                                                                             │                                       │
││ To add a new command to the TUI, you need to:                               │                                       │
││                                                                             │                                       │
││ 1. Register the command in `registry.rs`:                                   │                                       │
││    ```rust                                                                  │                                       │
││    registry.register(CommandDef::new(                                       │                                       │
││        "your-command",                                                      │                                       │
││        &["alias"],                                                          │                                       │
││        "Description",                                                       │                                       │
││        "/your-command [args]",                                              │                                       │
││        CommandCategory::General,                                            │                                       │
││        true,                                                                │                                       │
││    ));                                                                      │                                       │
││    ```                                                                      │                                       │
││                                                                             │                                       │
││ 2. Add the handler in `executor.rs`                                         │                                       │
││                                                                             │                                       │
││ > Thanks! Can you show me an example?                                       │                                       │
││                                                                             │                                       │
│├─────────────────────────────────────────────────────────────────────────────┤                                       │
││ > _                                                                         │                                       │
│├─────────────────────────────────────────────────────────────────────────────┤                                       │
││ Enter submit · Ctrl+K palette · Ctrl+M model · ? help           [ASK MODE] │                                        │
│╰─────────────────────────────────────────────────────────────────────────────╯                                       │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Scenario Details

- **ID:** `session_with_messages`
- **Category:** `views`
- **Generated:** 2026-01-28 13:37:31 UTC
