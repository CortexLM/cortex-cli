# Tool Running

**Category:** tools

**Description:** Tool actively executing with spinner

**Tags:** tool, running, executing

**Terminal Size:** 120x40

## Screenshot

```
┌ Tool Running ────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│                                                                                                                      │
│╭─────────────────────────────────────────────────────────────────────────────╮                                       │
││ > Run cargo build                                                           │                                       │
││                                                                             │                                       │
││ ◐ execute cargo build --release                                             │                                       │
││   │ Compiling cortex-core v0.1.0                                            │                                       │
││   │ Compiling cortex-tui v0.1.0                                             │                                       │
││   │ Building [=====>                    ] 23/89                             │                                       │
││                                                                             │                                       │
│├─────────────────────────────────────────────────────────────────────────────┤                                       │
││ > _                                                                         │                                       │
│├─────────────────────────────────────────────────────────────────────────────┤                                       │
││ Esc to interrupt                                               [STREAMING] │                                        │
│╰─────────────────────────────────────────────────────────────────────────────╯                                       │
│                                                                                                                      │
│Tool spinner: ◐ ◑ ◒ ◓ (half-circle rotation)                                                                          │
│Status dots: ○ pending, ◐◑◒◓ running, ● completed/failed                                                              │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
│                                                                                                                      │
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

- **ID:** `tool_running`
- **Category:** `tools`
- **Generated:** 2026-01-28 13:37:31 UTC
