# UI Previews

This directory contains ASCII art previews of all Cortex TUI components.

## Main Documentation

- **[COMPONENTS.md](COMPONENTS.md)** - Complete component gallery with all previews

## Individual Components

| Component | File |
|-----------|------|
| Card | [card.md](card.md) |
| Modal | [modal.md](modal.md) |
| Dropdown | [dropdown.md](dropdown.md) |
| TextInput | [text_input.md](text_input.md) |
| Panel | [panel.md](panel.md) |
| Selector | [selector.md](selector.md) |
| CheckboxGroup | [checkbox.md](checkbox.md) |
| RadioGroup | [radio.md](radio.md) |
| ScrollableList | [list.md](list.md) |
| Toast | [toast.md](toast.md) |
| LoadingSpinner | [spinner.md](spinner.md) |
| KeyHintsBar | [key_hints.md](key_hints.md) |
| Popup | [popup.md](popup.md) |
| Form | [form.md](form.md) |
| Border Styles | [borders.md](borders.md) |

## Regenerating Previews

To regenerate these previews after making changes to components:

```bash
cargo run -p cortex-tui-components --example dump_previews
```

This will update all markdown files in this directory with fresh ASCII renders.
