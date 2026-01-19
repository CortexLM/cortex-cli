//! Generic Form Widget
//!
//! A reusable form component that can render various field types
//! (Text, Secret, Number, Toggle, Select) and handle user input.

use ratatui::prelude::*;
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Widget};

// ============================================================
// FIELD KIND
// ============================================================

/// Type of a form field.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    /// Plain text input.
    Text,
    /// Masked text input (for passwords).
    Secret,
    /// Numeric input.
    Number,
    /// Boolean toggle.
    Toggle,
    /// Selection from a list of options.
    Select(Vec<String>),
}

// ============================================================
// FORM FIELD
// ============================================================

/// A single field in the form.
#[derive(Debug, Clone)]
pub struct FormField {
    /// Unique key for the field.
    pub key: String,
    /// Display label.
    pub label: String,
    /// Field type and configuration.
    pub kind: FieldKind,
    /// Current value as a string.
    pub value: String,
    /// Whether the field is required.
    pub required: bool,
    /// Placeholder text.
    pub placeholder: Option<String>,
    /// Cursor position (for text fields).
    pub cursor_pos: usize,
    /// Selected index (for Select fields).
    pub select_index: usize,
    /// Toggle state (for Toggle fields).
    pub toggle_state: bool,
}

impl FormField {
    /// Creates a new text field.
    pub fn text(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Text,
            value: String::new(),
            required: false,
            placeholder: None,
            cursor_pos: 0,
            select_index: 0,
            toggle_state: false,
        }
    }

    /// Creates a new secret (password) field.
    pub fn secret(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Secret,
            value: String::new(),
            required: false,
            placeholder: None,
            cursor_pos: 0,
            select_index: 0,
            toggle_state: false,
        }
    }

    /// Creates a new number field.
    pub fn number(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Number,
            value: String::new(),
            required: false,
            placeholder: None,
            cursor_pos: 0,
            select_index: 0,
            toggle_state: false,
        }
    }

    /// Creates a new toggle field.
    pub fn toggle(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Toggle,
            value: String::new(),
            required: false,
            placeholder: None,
            cursor_pos: 0,
            select_index: 0,
            toggle_state: false,
        }
    }

    /// Creates a new select field with options.
    pub fn select(key: impl Into<String>, label: impl Into<String>, options: Vec<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            kind: FieldKind::Select(options),
            value: String::new(),
            required: false,
            placeholder: None,
            cursor_pos: 0,
            select_index: 0,
            toggle_state: false,
        }
    }

    /// Sets the field as required.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }

    /// Sets the placeholder text.
    pub fn with_placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Sets the initial value.
    pub fn with_value(mut self, value: impl Into<String>) -> Self {
        let val = value.into();
        self.cursor_pos = val.len();
        self.value = val;
        self
    }

    /// Gets the display value for this field.
    pub fn display_value(&self) -> String {
        match &self.kind {
            FieldKind::Text | FieldKind::Number => self.value.clone(),
            FieldKind::Secret => "*".repeat(self.value.len()),
            FieldKind::Toggle => {
                if self.toggle_state {
                    "ON".to_string()
                } else {
                    "OFF".to_string()
                }
            }
            FieldKind::Select(options) => {
                if self.select_index < options.len() {
                    options[self.select_index].clone()
                } else {
                    String::new()
                }
            }
        }
    }
}

// ============================================================
// FORM STATE
// ============================================================

/// State for a generic form.
#[derive(Debug, Clone)]
pub struct FormState {
    /// Form title.
    pub title: String,
    /// Command associated with this form.
    pub command: String,
    /// List of fields.
    pub fields: Vec<FormField>,
    /// Index of the currently focused field.
    pub focus_index: usize,
    /// Scroll offset for the form.
    pub scroll_offset: usize,
}

impl FormState {
    /// Creates a new form state.
    pub fn new(
        title: impl Into<String>,
        command: impl Into<String>,
        fields: Vec<FormField>,
    ) -> Self {
        Self {
            title: title.into(),
            command: command.into(),
            fields,
            focus_index: 0,
            scroll_offset: 0,
        }
    }

    /// Moves focus to the next field.
    pub fn focus_next(&mut self) {
        if !self.fields.is_empty() {
            self.focus_index = (self.focus_index + 1) % (self.fields.len() + 1); // +1 for submit button
            self.ensure_visible();
        }
    }

    /// Moves focus to the previous field.
    pub fn focus_prev(&mut self) {
        if !self.fields.is_empty() {
            if self.focus_index == 0 {
                self.focus_index = self.fields.len(); // Submit button
            } else {
                self.focus_index -= 1;
            }
            self.ensure_visible();
        }
    }

    /// Ensures the focused field is visible.
    fn ensure_visible(&mut self) {
        let visible_items = 5;
        if self.focus_index < self.scroll_offset {
            self.scroll_offset = self.focus_index;
        } else if self.focus_index >= self.scroll_offset + visible_items {
            self.scroll_offset = self.focus_index.saturating_sub(visible_items - 1);
        }
    }

    /// Handles a character input for the current field.
    pub fn handle_char(&mut self, c: char) {
        if self.focus_index < self.fields.len() {
            let field = &mut self.fields[self.focus_index];
            match &field.kind {
                FieldKind::Text | FieldKind::Secret => {
                    field.value.insert(field.cursor_pos, c);
                    field.cursor_pos += 1;
                }
                FieldKind::Number => {
                    if c.is_ascii_digit() || (c == '-' && field.cursor_pos == 0) || c == '.' {
                        field.value.insert(field.cursor_pos, c);
                        field.cursor_pos += 1;
                    }
                }
                FieldKind::Toggle | FieldKind::Select(_) => {
                    // These don't accept character input
                }
            }
        }
    }

    /// Handles backspace for the current field.
    pub fn handle_backspace(&mut self) {
        if self.focus_index < self.fields.len() {
            let field = &mut self.fields[self.focus_index];
            match &field.kind {
                FieldKind::Text | FieldKind::Secret | FieldKind::Number => {
                    if field.cursor_pos > 0 {
                        field.cursor_pos -= 1;
                        field.value.remove(field.cursor_pos);
                    }
                }
                FieldKind::Toggle | FieldKind::Select(_) => {
                    // These don't handle backspace
                }
            }
        }
    }

    /// Handles left arrow key.
    pub fn handle_left(&mut self) {
        if self.focus_index < self.fields.len() {
            let field = &mut self.fields[self.focus_index];
            match &field.kind {
                FieldKind::Text | FieldKind::Secret | FieldKind::Number => {
                    if field.cursor_pos > 0 {
                        field.cursor_pos -= 1;
                    }
                }
                FieldKind::Select(options) => {
                    if field.select_index > 0 {
                        field.select_index -= 1;
                    } else if !options.is_empty() {
                        field.select_index = options.len() - 1;
                    }
                }
                FieldKind::Toggle => {
                    field.toggle_state = !field.toggle_state;
                }
            }
        }
    }

    /// Handles right arrow key.
    pub fn handle_right(&mut self) {
        if self.focus_index < self.fields.len() {
            let field = &mut self.fields[self.focus_index];
            match &field.kind {
                FieldKind::Text | FieldKind::Secret | FieldKind::Number => {
                    if field.cursor_pos < field.value.len() {
                        field.cursor_pos += 1;
                    }
                }
                FieldKind::Select(options) => {
                    if !options.is_empty() {
                        field.select_index = (field.select_index + 1) % options.len();
                    }
                }
                FieldKind::Toggle => {
                    field.toggle_state = !field.toggle_state;
                }
            }
        }
    }

    /// Toggles the current field (for Toggle and Select types).
    pub fn toggle_current(&mut self) {
        if self.focus_index < self.fields.len() {
            let field = &mut self.fields[self.focus_index];
            match &field.kind {
                FieldKind::Toggle => {
                    field.toggle_state = !field.toggle_state;
                }
                FieldKind::Select(options) => {
                    if !options.is_empty() {
                        field.select_index = (field.select_index + 1) % options.len();
                    }
                }
                _ => {}
            }
        }
    }

    /// Returns true if submit button is focused.
    pub fn is_submit_focused(&self) -> bool {
        self.focus_index == self.fields.len()
    }
}

// ============================================================
// FORM MODAL COLORS
// ============================================================

/// Colors used by the form modal.
#[derive(Debug, Clone, Copy)]
pub struct FormModalColors {
    pub background: Color,
    pub border: Color,
    pub border_focused: Color,
    pub text: Color,
    pub text_dim: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub surface: Color,
}

impl Default for FormModalColors {
    fn default() -> Self {
        Self {
            background: Color::Rgb(10, 10, 15),
            border: Color::Rgb(60, 60, 70),
            border_focused: Color::Rgb(0, 200, 200),
            text: Color::Rgb(220, 220, 230),
            text_dim: Color::Rgb(150, 150, 160),
            text_muted: Color::Rgb(100, 100, 110),
            accent: Color::Rgb(0, 200, 200),
            surface: Color::Rgb(25, 25, 35),
        }
    }
}

// ============================================================
// FORM MODAL WIDGET
// ============================================================

/// A modal form widget for rendering form dialogs.
pub struct FormModal<'a> {
    /// The form state to render.
    state: &'a FormState,
    /// Colors for the modal.
    pub colors: FormModalColors,
}

impl<'a> FormModal<'a> {
    /// Creates a new form modal widget.
    pub fn new(state: &'a FormState) -> Self {
        Self {
            state,
            colors: FormModalColors::default(),
        }
    }

    /// Sets custom colors for the modal.
    pub fn colors(mut self, colors: FormModalColors) -> Self {
        self.colors = colors;
        self
    }

    /// Calculates a centered rectangle within the given area.
    pub fn centered_rect(area: Rect, percent_x: u16, percent_y: u16) -> Rect {
        let popup_width = area.width * percent_x / 100;
        let popup_height = area.height * percent_y / 100;
        let x = (area.width.saturating_sub(popup_width)) / 2;
        let y = (area.height.saturating_sub(popup_height)) / 2;
        Rect::new(
            area.x + x,
            area.y + y,
            popup_width.min(area.width),
            popup_height.min(area.height),
        )
    }
}

impl<'a> Widget for FormModal<'a> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        // Calculate modal area (centered, 60% width, 70% height)
        let modal_area = Self::centered_rect(area, 60, 70);

        // Clear the background for opaque rendering
        Clear.render(modal_area, buf);

        // Fill with background color
        for y in modal_area.y..modal_area.y + modal_area.height {
            for x in modal_area.x..modal_area.x + modal_area.width {
                if let Some(cell) = buf.cell_mut(Position::new(x, y)) {
                    cell.set_bg(self.colors.background);
                }
            }
        }

        // Draw the border block with title
        let block = Block::default()
            .title(format!(" {} ", self.state.title))
            .title_style(Style::default().fg(self.colors.accent).bold())
            .borders(Borders::ALL)
            .border_style(Style::default().fg(self.colors.border))
            .style(Style::default().bg(self.colors.background));

        let inner_area = block.inner(modal_area);
        block.render(modal_area, buf);

        // Render fields
        let field_height = 2u16; // Label + input per field
        let mut y_offset = 0u16;

        for (idx, field) in self.state.fields.iter().enumerate() {
            if y_offset + field_height > inner_area.height.saturating_sub(2) {
                break; // Leave room for submit button
            }

            let is_focused = idx == self.state.focus_index;
            let label_style = if is_focused {
                Style::default().fg(self.colors.accent).bold()
            } else {
                Style::default().fg(self.colors.text)
            };

            // Render label
            let label_area = Rect::new(
                inner_area.x + 1,
                inner_area.y + y_offset,
                inner_area.width.saturating_sub(2),
                1,
            );

            let label_text = if field.required {
                format!("{} *", field.label)
            } else {
                field.label.clone()
            };

            Paragraph::new(label_text)
                .style(label_style)
                .render(label_area, buf);

            y_offset += 1;

            // Render input field
            let input_area = Rect::new(
                inner_area.x + 1,
                inner_area.y + y_offset,
                inner_area.width.saturating_sub(2),
                1,
            );

            let (display_value, input_style) = match &field.kind {
                FieldKind::Text | FieldKind::Number => {
                    let val = if field.value.is_empty() {
                        field.placeholder.clone().unwrap_or_default()
                    } else {
                        field.value.clone()
                    };
                    let style = if field.value.is_empty() && field.placeholder.is_some() {
                        Style::default().fg(self.colors.text_muted)
                    } else {
                        Style::default().fg(self.colors.text)
                    };
                    (val, style)
                }
                FieldKind::Secret => {
                    let val = if field.value.is_empty() {
                        field.placeholder.clone().unwrap_or_default()
                    } else {
                        "*".repeat(field.value.len())
                    };
                    let style = if field.value.is_empty() && field.placeholder.is_some() {
                        Style::default().fg(self.colors.text_muted)
                    } else {
                        Style::default().fg(self.colors.text)
                    };
                    (val, style)
                }
                FieldKind::Toggle => {
                    let val = if field.toggle_state {
                        "[x] ON ".to_string()
                    } else {
                        "[ ] OFF".to_string()
                    };
                    (val, Style::default().fg(self.colors.text))
                }
                FieldKind::Select(options) => {
                    let current = if field.select_index < options.len() {
                        &options[field.select_index]
                    } else {
                        ""
                    };
                    let val = format!("{} v", current); // dropdown indicator
                    (val, Style::default().fg(self.colors.text))
                }
            };

            // Draw input background
            let input_bg_style = if is_focused {
                Style::default().bg(self.colors.surface)
            } else {
                Style::default().bg(self.colors.background)
            };

            for x in input_area.x..input_area.x + input_area.width {
                if let Some(cell) = buf.cell_mut(Position::new(x, input_area.y)) {
                    cell.set_style(input_bg_style);
                }
            }

            Paragraph::new(display_value)
                .style(input_style.bg(if is_focused {
                    self.colors.surface
                } else {
                    self.colors.background
                }))
                .render(input_area, buf);

            // Show cursor for text fields when focused
            if is_focused {
                match &field.kind {
                    FieldKind::Text | FieldKind::Secret | FieldKind::Number => {
                        let cursor_x = input_area.x + field.cursor_pos as u16;
                        if cursor_x < input_area.x + input_area.width {
                            if let Some(cell) = buf.cell_mut(Position::new(cursor_x, input_area.y))
                            {
                                cell.set_style(
                                    Style::default()
                                        .bg(self.colors.accent)
                                        .fg(self.colors.background),
                                );
                            }
                        }
                    }
                    _ => {}
                }
            }

            y_offset += 1;
        }

        // Render submit button at the bottom
        let submit_y = inner_area.y + inner_area.height.saturating_sub(1);
        let submit_text = "[ Submit ]";
        let submit_x =
            inner_area.x + (inner_area.width.saturating_sub(submit_text.len() as u16)) / 2;

        let submit_style = if self.state.is_submit_focused() {
            Style::default()
                .fg(self.colors.background)
                .bg(self.colors.accent)
                .bold()
        } else {
            Style::default().fg(self.colors.text_dim)
        };

        let submit_area = Rect::new(submit_x, submit_y, submit_text.len() as u16, 1);
        Paragraph::new(submit_text)
            .style(submit_style)
            .render(submit_area, buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_field_builders() {
        let text_field = FormField::text("username", "Username")
            .required()
            .with_placeholder("Enter username");
        assert_eq!(text_field.key, "username");
        assert_eq!(text_field.label, "Username");
        assert!(text_field.required);
        assert_eq!(text_field.placeholder, Some("Enter username".to_string()));

        let secret_field = FormField::secret("password", "Password");
        assert!(matches!(secret_field.kind, FieldKind::Secret));

        let number_field = FormField::number("age", "Age").with_value("25");
        assert!(matches!(number_field.kind, FieldKind::Number));
        assert_eq!(number_field.value, "25");

        let toggle_field = FormField::toggle("enabled", "Enabled");
        assert!(matches!(toggle_field.kind, FieldKind::Toggle));

        let select_field = FormField::select(
            "color",
            "Color",
            vec!["Red".to_string(), "Green".to_string(), "Blue".to_string()],
        );
        assert!(matches!(select_field.kind, FieldKind::Select(_)));
    }

    #[test]
    fn test_form_state_navigation() {
        let fields = vec![
            FormField::text("field1", "Field 1"),
            FormField::text("field2", "Field 2"),
            FormField::text("field3", "Field 3"),
        ];
        let mut state = FormState::new("Test Form", "test_command", fields);

        assert_eq!(state.focus_index, 0);

        state.focus_next();
        assert_eq!(state.focus_index, 1);

        state.focus_next();
        assert_eq!(state.focus_index, 2);

        state.focus_next();
        assert_eq!(state.focus_index, 3); // Submit button

        state.focus_next();
        assert_eq!(state.focus_index, 0); // Wrap around

        state.focus_prev();
        assert_eq!(state.focus_index, 3); // Submit button

        state.focus_prev();
        assert_eq!(state.focus_index, 2);
    }

    #[test]
    fn test_form_state_text_input() {
        let fields = vec![FormField::text("name", "Name")];
        let mut state = FormState::new("Test", "cmd", fields);

        state.handle_char('H');
        state.handle_char('i');
        assert_eq!(state.fields[0].value, "Hi");
        assert_eq!(state.fields[0].cursor_pos, 2);

        state.handle_backspace();
        assert_eq!(state.fields[0].value, "H");
        assert_eq!(state.fields[0].cursor_pos, 1);

        state.handle_left();
        assert_eq!(state.fields[0].cursor_pos, 0);

        state.handle_right();
        assert_eq!(state.fields[0].cursor_pos, 1);
    }

    #[test]
    fn test_form_state_toggle() {
        let fields = vec![FormField::toggle("enabled", "Enabled")];
        let mut state = FormState::new("Test", "cmd", fields);

        assert!(!state.fields[0].toggle_state);

        state.toggle_current();
        assert!(state.fields[0].toggle_state);

        state.toggle_current();
        assert!(!state.fields[0].toggle_state);
    }

    #[test]
    fn test_form_state_select() {
        let options = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let fields = vec![FormField::select("opt", "Option", options)];
        let mut state = FormState::new("Test", "cmd", fields);

        assert_eq!(state.fields[0].select_index, 0);

        state.handle_right();
        assert_eq!(state.fields[0].select_index, 1);

        state.handle_right();
        assert_eq!(state.fields[0].select_index, 2);

        state.handle_right();
        assert_eq!(state.fields[0].select_index, 0); // Wrap around

        state.handle_left();
        assert_eq!(state.fields[0].select_index, 2);
    }

    #[test]
    fn test_number_field_validation() {
        let fields = vec![FormField::number("count", "Count")];
        let mut state = FormState::new("Test", "cmd", fields);

        state.handle_char('1');
        state.handle_char('2');
        state.handle_char('3');
        assert_eq!(state.fields[0].value, "123");

        // Letters should be ignored
        state.handle_char('a');
        assert_eq!(state.fields[0].value, "123");

        // Decimal point should work
        state.handle_char('.');
        state.handle_char('5');
        assert_eq!(state.fields[0].value, "123.5");
    }

    #[test]
    fn test_centered_rect() {
        let area = Rect::new(0, 0, 100, 50);
        let centered = FormModal::centered_rect(area, 50, 50);

        assert_eq!(centered.width, 50);
        assert_eq!(centered.height, 25);
        assert_eq!(centered.x, 25);
        assert_eq!(centered.y, 12);
    }
}
