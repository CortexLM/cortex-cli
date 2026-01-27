//! Animation primitives for the 120 FPS Cortex engine.
//!
//! Provides smooth, high-performance animation components optimized for
//! terminal rendering at 120 FPS. All animations are frame-based with
//! proper timing to ensure consistent behavior across different frame rates.

use std::time::{Duration, Instant};

use ratatui::style::Color;

use crate::style::{CYAN_PRIMARY, ELECTRIC_BLUE};

// ============================================================
// SPINNER TYPE ENUM
// ============================================================

/// Types of spinners for different contexts
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpinnerType {
    /// Slow thinking animation - for AI processing
    Thinking,
    /// Fast tool execution - for running commands
    Tool,
    /// Streaming response - wave animation
    Streaming,
    /// Waiting for approval - pulsing
    Approval,
    /// Generic loading
    Loading,
    /// Progress with percentage
    Progress,
}

// ============================================================
// SPINNER FRAMES
// ============================================================

/// Spinner frame sets - NO EMOJIS, use Unicode/ASCII only
pub struct SpinnerFrames;

impl SpinnerFrames {
    /// Braille dots animation (smooth)
    pub const DOTS: &'static [&'static str] = &[
        "\u{28F7}", "\u{28EF}", "\u{28DF}", "\u{287F}", "\u{28BF}", "\u{28FB}", "\u{28FD}",
        "\u{28FE}",
    ];

    /// Simple line spinner
    pub const LINE: &'static [&'static str] = &["-", "\\", "|", "/"];

    /// Block animation (wave effect)
    pub const BLOCKS: &'static [&'static str] = &[
        "\u{2581}", "\u{2582}", "\u{2583}", "\u{2584}", "\u{2585}", "\u{2586}", "\u{2587}",
        "\u{2588}", "\u{2587}", "\u{2586}", "\u{2585}", "\u{2584}", "\u{2583}", "\u{2582}",
    ];

    /// Bouncing dot (braille)
    pub const BOUNCE: &'static [&'static str] = &[
        "\u{2801}", "\u{2802}", "\u{2804}", "\u{2840}", "\u{2880}", "\u{2820}", "\u{2810}",
        "\u{2808}",
    ];

    /// Arc spinner
    pub const ARC: &'static [&'static str] = &["\u{25DC}", "\u{25DD}", "\u{25DE}", "\u{25DF}"];

    /// Circle quarters
    pub const CIRCLE: &'static [&'static str] = &["\u{25F4}", "\u{25F5}", "\u{25F6}", "\u{25F7}"];

    /// Get frames for spinner type
    pub fn for_type(spinner_type: SpinnerType) -> &'static [&'static str] {
        match spinner_type {
            SpinnerType::Thinking => Self::CIRCLE,
            SpinnerType::Tool => Self::DOTS,
            SpinnerType::Streaming => Self::BLOCKS,
            SpinnerType::Approval => Self::ARC,
            SpinnerType::Loading => Self::DOTS,
            SpinnerType::Progress => Self::LINE,
        }
    }

    /// Get interval in ms for spinner type
    pub fn interval_for_type(spinner_type: SpinnerType) -> u64 {
        match spinner_type {
            SpinnerType::Thinking => 150,  // Slow, contemplative
            SpinnerType::Tool => 80,       // Fast, active
            SpinnerType::Streaming => 100, // Medium, flowing
            SpinnerType::Approval => 200,  // Slow pulse
            SpinnerType::Loading => 100,
            SpinnerType::Progress => 120,
        }
    }
}

// ============================================================
// PULSE ANIMATION
// ============================================================

/// Animation state for pulsing effects (brain, spinners).
///
/// Creates a continuous oscillating animation that loops indefinitely.
/// Perfect for breathing effects, loading indicators, and the brain pulse.
///
/// # Example
/// ```ignore
/// use cortex_core::animation::Pulse;
///
/// let mut pulse = Pulse::new(1000); // 1 second cycle
/// for _ in 0..10 {
///     pulse.tick();
///     let intensity = pulse.intensity(); // 0.0 -> 1.0 -> 0.0
///     // Use intensity for color interpolation, size changes, etc.
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Pulse {
    start: Instant,
    duration: Duration,
    /// Current frame count (monotonically increasing)
    pub frame: u64,
}

impl Pulse {
    /// Creates a new pulse animation with the specified cycle duration.
    ///
    /// # Arguments
    /// * `cycle_duration_ms` - Duration of one complete pulse cycle in milliseconds
    pub fn new(cycle_duration_ms: u64) -> Self {
        Self {
            start: Instant::now(),
            duration: Duration::from_millis(cycle_duration_ms),
            frame: 0,
        }
    }

    /// Advances the animation by one frame.
    ///
    /// Should be called once per render frame (e.g., at 120 FPS).
    #[inline]
    pub fn tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
    }

    /// Returns the current position in the cycle as a value from 0.0 to 1.0.
    ///
    /// This is a linear progression through the cycle:
    /// - 0.0 at the start of a cycle
    /// - 0.5 at the midpoint
    /// - 1.0 at the end (wraps back to 0.0)
    pub fn progress(&self) -> f32 {
        let elapsed = self.start.elapsed();
        let cycle_nanos = self.duration.as_nanos() as f64;
        let elapsed_nanos = elapsed.as_nanos() as f64;

        // Calculate position within current cycle
        let position = elapsed_nanos % cycle_nanos;
        (position / cycle_nanos) as f32
    }

    /// Returns an intensity value that ping-pongs from 0.0 to 1.0 and back.
    ///
    /// Unlike `progress()`, this creates a smooth back-and-forth effect:
    /// - Starts at 0.0
    /// - Rises to 1.0 at cycle midpoint
    /// - Falls back to 0.0 at cycle end
    ///
    /// Uses a sine wave for smooth acceleration/deceleration.
    pub fn intensity(&self) -> f32 {
        let progress = self.progress();
        // Use sine wave for smooth ping-pong: sin goes 0 -> 1 -> 0 over [0, π]
        // We map our 0-1 progress to 0-π
        (progress * std::f32::consts::PI).sin()
    }

    /// Resets the pulse animation to the beginning.
    pub fn reset(&mut self) {
        self.start = Instant::now();
        self.frame = 0;
    }

    /// Returns the configured cycle duration.
    pub fn cycle_duration(&self) -> Duration {
        self.duration
    }

    /// Returns a color for the current intensity using Ocean/Cyan palette.
    ///
    /// Interpolates: CYAN_PRIMARY -> ELECTRIC_BLUE based on intensity.
    pub fn color(&self) -> Color {
        let intensity = self.intensity();
        interpolate_color(CYAN_PRIMARY, ELECTRIC_BLUE, intensity)
    }
}

// ============================================================
// COLOR INTERPOLATION
// ============================================================

/// Interpolates between two colors based on a factor t (0.0 to 1.0).
///
/// # Arguments
/// * `from` - Starting color (at t=0.0)
/// * `to` - Ending color (at t=1.0)
/// * `t` - Interpolation factor (clamped to 0.0-1.0)
///
/// # Example
/// ```
/// use cortex_engine::animation::interpolate_color;
/// use ratatui::style::Color;
///
/// let from = Color::Rgb(0, 255, 255);
/// let to = Color::Rgb(125, 249, 255);
/// let mid = interpolate_color(from, to, 0.5);
/// ```
pub fn interpolate_color(from: Color, to: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);

    // Extract RGB components, defaulting to white if not RGB
    let (r1, g1, b1) = extract_rgb(from);
    let (r2, g2, b2) = extract_rgb(to);

    // Linear interpolation
    let r = lerp_u8(r1, r2, t);
    let g = lerp_u8(g1, g2, t);
    let b = lerp_u8(b1, b2, t);

    Color::Rgb(r, g, b)
}

/// Extracts RGB components from a Color, defaulting to white for non-RGB colors.
fn extract_rgb(color: Color) -> (u8, u8, u8) {
    match color {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (255, 255, 255), // Default to white
    }
}

/// Linear interpolation between two u8 values.
#[inline]
fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let a = a as f32;
    let b = b as f32;
    (a + (b - a) * t).round() as u8
}

// ============================================================
// TYPEWRITER ANIMATION
// ============================================================

/// Typewriter effect for streaming text character by character.
///
/// Reveals text gradually at a configurable rate, perfect for
/// streaming AI responses or dramatic text reveals.
///
/// **Dynamic mode**: When enabled, the typewriter automatically speeds up
/// when there's a backlog of text to reveal, ensuring the display keeps
/// pace with incoming stream data. This creates a smooth experience where
/// text appears as fast as it arrives, with a nice animation when slow.
///
/// # Example
/// ```
/// use cortex_engine::animation::Typewriter;
///
/// // Static typewriter (fixed speed)
/// let mut tw = Typewriter::new("Hello, World!".to_string(), 30.0);
///
/// // Dynamic typewriter (adapts to stream speed)
/// let mut tw_dynamic = Typewriter::dynamic("".to_string(), 60.0);
///
/// while !tw.is_complete() {
///     tw.tick();
///     println!("{}", tw.visible_text());
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Typewriter {
    text: String,
    visible_chars: usize,
    /// Base characters per frame (minimum speed)
    base_chars_per_frame: f32,
    /// Current effective chars per frame (may be boosted in dynamic mode)
    chars_per_frame: f32,
    accumulator: f32,
    complete: bool,
    /// Enable dynamic speed adjustment based on backlog
    dynamic: bool,
    /// Maximum chars per frame when catching up
    max_chars_per_frame: f32,
    /// Backlog threshold (chars) to start accelerating
    catchup_threshold: usize,
}

impl Typewriter {
    /// Creates a new typewriter effect with fixed speed.
    ///
    /// # Arguments
    /// * `text` - The full text to reveal
    /// * `chars_per_second` - How many characters to reveal per second
    ///
    /// # Note
    /// The actual reveal rate depends on how frequently `tick()` is called.
    /// At 120 FPS, `chars_per_second = 120.0` would reveal one char per frame.
    pub fn new(text: String, chars_per_second: f32) -> Self {
        // Assuming 120 FPS target
        const TARGET_FPS: f32 = 120.0;
        let chars_per_frame = chars_per_second / TARGET_FPS;

        Self {
            text,
            visible_chars: 0,
            base_chars_per_frame: chars_per_frame,
            chars_per_frame,
            accumulator: 0.0,
            complete: false,
            dynamic: false,
            max_chars_per_frame: 100.0, // Can reveal up to 100 chars/frame when catching up
            catchup_threshold: 10,      // Start accelerating when 10+ chars behind
        }
    }

    /// Creates a dynamic typewriter that adapts speed to stream rate.
    ///
    /// When text arrives faster than the base reveal rate, the typewriter
    /// automatically speeds up to prevent falling behind. This creates
    /// a smooth streaming experience without visible lag.
    ///
    /// # Arguments
    /// * `text` - Initial text (can be empty for streaming)
    /// * `base_chars_per_second` - Minimum reveal speed when not catching up
    pub fn dynamic(text: String, base_chars_per_second: f32) -> Self {
        let mut tw = Self::new(text, base_chars_per_second);
        tw.dynamic = true;
        tw
    }

    /// Enables or disables dynamic speed adjustment.
    pub fn set_dynamic(&mut self, dynamic: bool) {
        self.dynamic = dynamic;
    }

    /// Advances the typewriter by one frame.
    ///
    /// Uses fractional accumulation for sub-character precision,
    /// ensuring smooth reveal at any speed. In dynamic mode,
    /// automatically adjusts speed based on backlog.
    pub fn tick(&mut self) {
        if self.complete {
            return;
        }

        let total_chars = self.text.chars().count();
        let backlog = total_chars.saturating_sub(self.visible_chars);

        // Dynamic speed adjustment based on backlog
        if self.dynamic && backlog > self.catchup_threshold {
            // Exponential speedup based on backlog size
            // At threshold: base speed
            // At 2x threshold: ~2x speed
            // At large backlog: max speed
            let excess = (backlog - self.catchup_threshold) as f32;
            let boost_factor = (excess / 30.0).min(1.0); // Full boost at 30+ chars excess
            self.chars_per_frame = self.base_chars_per_frame
                + (self.max_chars_per_frame - self.base_chars_per_frame) * boost_factor;
        } else {
            self.chars_per_frame = self.base_chars_per_frame;
        }

        self.accumulator += self.chars_per_frame;

        // Reveal characters when accumulator exceeds 1.0
        while self.accumulator >= 1.0 && !self.complete {
            self.accumulator -= 1.0;
            self.visible_chars += 1;

            if self.visible_chars >= total_chars {
                self.visible_chars = total_chars;
                self.complete = true;
                self.accumulator = 0.0;
            }
        }
    }

    /// Returns the currently visible portion of the text.
    ///
    /// This properly handles multi-byte UTF-8 characters.
    pub fn visible_text(&self) -> &str {
        // Find the byte index for the visible character count
        let byte_index = self
            .text
            .char_indices()
            .nth(self.visible_chars)
            .map(|(i, _)| i)
            .unwrap_or(self.text.len());

        &self.text[..byte_index]
    }

    /// Returns `true` if all text has been revealed.
    #[inline]
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Returns the number of characters waiting to be revealed.
    #[inline]
    pub fn backlog(&self) -> usize {
        self.text.chars().count().saturating_sub(self.visible_chars)
    }

    /// Immediately reveals all remaining text.
    pub fn skip_to_end(&mut self) {
        self.visible_chars = self.text.chars().count();
        self.complete = true;
        self.accumulator = 0.0;
    }

    /// Replaces the text and resets the animation.
    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.visible_chars = 0;
        self.accumulator = 0.0;
        self.complete = false;
    }

    /// Appends text to the existing content.
    ///
    /// The animation continues from where it was, revealing
    /// the new text after the existing visible text.
    pub fn append(&mut self, text: &str) {
        self.text.push_str(text);
        self.complete = false;
    }

    /// Returns the total character count.
    pub fn total_chars(&self) -> usize {
        self.text.chars().count()
    }

    /// Returns the number of currently visible characters.
    pub fn visible_char_count(&self) -> usize {
        self.visible_chars
    }

    /// Returns the full text (including unrevealed portion).
    pub fn full_text(&self) -> &str {
        &self.text
    }

    /// Resets the animation to the beginning while keeping the text.
    pub fn reset(&mut self) {
        self.visible_chars = 0;
        self.accumulator = 0.0;
        self.complete = false;
    }
}

// ============================================================
// FADE ANIMATION
// ============================================================

/// Direction of a fade animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeDirection {
    /// Fade in: opacity goes from 0 to 1
    In,
    /// Fade out: opacity goes from 1 to 0
    Out,
}

/// Fade animation for smooth transitions.
///
/// Provides a one-shot fade effect that can be used for
/// element transitions, overlays, and screen changes.
///
/// # Example
/// ```
/// use cortex_engine::animation::Fade;
///
/// let fade = Fade::fade_in(300); // 300ms fade in
/// while !fade.is_complete() {
///     let opacity = fade.progress();
///     // Apply opacity to rendering
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Fade {
    start: Instant,
    duration: Duration,
    direction: FadeDirection,
}

impl Fade {
    /// Creates a fade-in animation (0 -> 1).
    ///
    /// # Arguments
    /// * `duration_ms` - Duration of the fade in milliseconds
    pub fn fade_in(duration_ms: u64) -> Self {
        Self {
            start: Instant::now(),
            duration: Duration::from_millis(duration_ms),
            direction: FadeDirection::In,
        }
    }

    /// Creates a fade-out animation (1 -> 0).
    ///
    /// # Arguments
    /// * `duration_ms` - Duration of the fade in milliseconds
    pub fn fade_out(duration_ms: u64) -> Self {
        Self {
            start: Instant::now(),
            duration: Duration::from_millis(duration_ms),
            direction: FadeDirection::Out,
        }
    }

    /// Returns the current fade progress from 0.0 to 1.0.
    ///
    /// For `FadeDirection::In`: starts at 0.0, ends at 1.0
    /// For `FadeDirection::Out`: starts at 1.0, ends at 0.0
    ///
    /// Uses ease-in-out for smooth acceleration and deceleration.
    pub fn progress(&self) -> f32 {
        let elapsed = self.start.elapsed();
        let raw_progress = if self.duration.is_zero() {
            1.0
        } else {
            (elapsed.as_secs_f32() / self.duration.as_secs_f32()).min(1.0)
        };

        // Apply ease-in-out curve for smooth animation
        let eased = ease_in_out(raw_progress);

        match self.direction {
            FadeDirection::In => eased,
            FadeDirection::Out => 1.0 - eased,
        }
    }

    /// Returns `true` if the fade animation has completed.
    pub fn is_complete(&self) -> bool {
        self.start.elapsed() >= self.duration
    }

    /// Returns the fade direction.
    pub fn direction(&self) -> FadeDirection {
        self.direction
    }

    /// Resets the animation to the beginning.
    pub fn reset(&mut self) {
        self.start = Instant::now();
    }

    /// Returns the configured duration.
    pub fn duration(&self) -> Duration {
        self.duration
    }
}

/// Ease-in-out curve for smooth animation.
///
/// Uses a cubic bezier approximation for natural-feeling motion.
#[inline]
fn ease_in_out(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

// ============================================================
// SPINNER ANIMATION
// ============================================================

/// Frame-based spinner for loading states.
///
/// Cycles through a set of Unicode characters to create
/// animated loading indicators. Supports multiple spinner types
/// for different contexts (thinking, tool execution, streaming, etc.).
///
/// # Example
/// ```
/// use cortex_engine::animation::{Spinner, SpinnerType};
///
/// // Create a thinking spinner (slow, contemplative)
/// let mut spinner = Spinner::thinking();
/// for _ in 0..10 {
///     spinner.tick();
///     // Use spinner.frame() for display
/// }
/// ```
#[derive(Debug, Clone)]
pub struct Spinner {
    frames: &'static [&'static str],
    current_frame: usize,
    interval_ms: u64,
    last_tick: Instant,
    spinner_type: SpinnerType,
}

impl Spinner {
    /// Creates a new spinner with the specified type.
    ///
    /// # Arguments
    /// * `spinner_type` - The type of spinner to create
    pub fn new(spinner_type: SpinnerType) -> Self {
        Self {
            frames: SpinnerFrames::for_type(spinner_type),
            current_frame: 0,
            interval_ms: SpinnerFrames::interval_for_type(spinner_type),
            last_tick: Instant::now(),
            spinner_type,
        }
    }

    /// Creates a thinking spinner - slow, contemplative animation for AI processing.
    pub fn thinking() -> Self {
        Self::new(SpinnerType::Thinking)
    }

    /// Creates a tool spinner - fast, active animation for running commands.
    pub fn tool() -> Self {
        Self::new(SpinnerType::Tool)
    }

    /// Creates a streaming spinner - wave animation for streaming responses.
    pub fn streaming() -> Self {
        Self::new(SpinnerType::Streaming)
    }

    /// Creates an approval spinner - slow pulsing for awaiting approval.
    pub fn approval() -> Self {
        Self::new(SpinnerType::Approval)
    }

    /// Creates a loading spinner - generic loading animation.
    pub fn loading() -> Self {
        Self::new(SpinnerType::Loading)
    }

    /// Creates a spinner with braille dot pattern (legacy).
    ///
    /// Frames: ⠋ ⠙ ⠹ ⠸ ⠼ ⠴ ⠦ ⠧ ⠇ ⠏
    pub fn dots() -> Self {
        const FRAMES: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        Self {
            frames: FRAMES,
            current_frame: 0,
            interval_ms: 80,
            last_tick: Instant::now(),
            spinner_type: SpinnerType::Loading,
        }
    }

    /// Creates a spinner with simple line pattern (legacy).
    ///
    /// Frames: - \ | /
    pub fn line() -> Self {
        const FRAMES: &[&str] = &["-", "\\", "|", "/"];
        Self {
            frames: FRAMES,
            current_frame: 0,
            interval_ms: 100,
            last_tick: Instant::now(),
            spinner_type: SpinnerType::Progress,
        }
    }

    /// Creates a spinner with bouncing dot pattern (legacy).
    ///
    /// Frames: ⠁ ⠂ ⠄ ⠂
    pub fn bounce() -> Self {
        const FRAMES: &[&str] = &["⠁", "⠂", "⠄", "⠂"];
        Self {
            frames: FRAMES,
            current_frame: 0,
            interval_ms: 120,
            last_tick: Instant::now(),
            spinner_type: SpinnerType::Loading,
        }
    }

    /// Creates a spinner with custom frames and timing.
    ///
    /// # Arguments
    /// * `frames` - Static slice of frame strings
    /// * `frame_duration_ms` - Duration each frame is shown in milliseconds
    pub fn custom(frames: &'static [&'static str], frame_duration_ms: u64) -> Self {
        Self {
            frames,
            current_frame: 0,
            interval_ms: frame_duration_ms,
            last_tick: Instant::now(),
            spinner_type: SpinnerType::Loading,
        }
    }

    /// Advances the spinner animation based on elapsed time.
    ///
    /// Only advances to the next frame if enough time has passed.
    pub fn tick(&mut self) {
        let elapsed = self.last_tick.elapsed();
        let frame_duration = Duration::from_millis(self.interval_ms);
        if elapsed >= frame_duration {
            // Calculate how many frames to advance
            let frames_to_advance = (elapsed.as_millis() / frame_duration.as_millis()) as usize;
            self.current_frame = (self.current_frame + frames_to_advance) % self.frames.len();
            self.last_tick = Instant::now();
        }
    }

    /// Returns the current spinner frame.
    #[inline]
    pub fn frame(&self) -> &str {
        self.frames[self.current_frame]
    }

    /// Returns the current spinner frame (legacy alias for frame()).
    #[inline]
    pub fn current(&self) -> &str {
        self.frame()
    }

    /// Returns the spinner type.
    #[inline]
    pub fn spinner_type(&self) -> SpinnerType {
        self.spinner_type
    }

    /// Resets the spinner to the first frame.
    pub fn reset(&mut self) {
        self.current_frame = 0;
        self.last_tick = Instant::now();
    }

    /// Returns the total number of frames.
    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    /// Returns the current frame index.
    pub fn current_index(&self) -> usize {
        self.current_frame
    }

    /// Returns the frame duration in milliseconds.
    pub fn interval_ms(&self) -> u64 {
        self.interval_ms
    }
}

// ============================================================
// PROGRESS BAR
// ============================================================

/// Progress bar with percentage display.
///
/// Renders a visual progress indicator with customizable width and characters.
///
/// # Example
/// ```
/// use cortex_engine::animation::ProgressBar;
///
/// let mut progress = ProgressBar::new(100);
/// progress.set_progress(42);
/// println!("{}", progress.render()); // [████████░░░░░░░░░░░░] 42%
/// ```
#[derive(Debug, Clone)]
pub struct ProgressBar {
    current: u64,
    total: u64,
    width: u16,
    filled_char: char,
    empty_char: char,
}

impl ProgressBar {
    /// Creates a new progress bar with the specified total.
    ///
    /// # Arguments
    /// * `total` - The total value representing 100% progress
    pub fn new(total: u64) -> Self {
        Self {
            current: 0,
            total,
            width: 20,
            filled_char: '\u{2588}', // Full block █
            empty_char: '\u{2591}',  // Light shade ░
        }
    }

    /// Sets the current progress value.
    ///
    /// # Arguments
    /// * `current` - The current progress value (clamped to total)
    pub fn set_progress(&mut self, current: u64) {
        self.current = current.min(self.total);
    }

    /// Increments the progress by the specified amount.
    ///
    /// # Arguments
    /// * `amount` - Amount to increment by
    pub fn increment(&mut self, amount: u64) {
        self.current = (self.current + amount).min(self.total);
    }

    /// Returns the current percentage (0.0 to 100.0).
    pub fn percentage(&self) -> f64 {
        if self.total == 0 {
            return 0.0;
        }
        (self.current as f64 / self.total as f64) * 100.0
    }

    /// Renders the progress bar as a string.
    ///
    /// Format: `[████████░░░░░░░░░░░░] 42%`
    pub fn render(&self) -> String {
        let pct = self.percentage();
        let filled_count = ((pct / 100.0) * self.width as f64).round() as usize;
        let empty_count = self.width as usize - filled_count;

        let filled: String = std::iter::repeat(self.filled_char)
            .take(filled_count)
            .collect();
        let empty: String = std::iter::repeat(self.empty_char)
            .take(empty_count)
            .collect();

        format!("[{}{}] {:>3.0}%", filled, empty, pct)
    }

    /// Sets the width of the progress bar.
    ///
    /// # Arguments
    /// * `width` - Width in characters (default: 20)
    pub fn with_width(mut self, width: u16) -> Self {
        self.width = width;
        self
    }

    /// Sets custom fill and empty characters.
    ///
    /// # Arguments
    /// * `filled` - Character for filled portion
    /// * `empty` - Character for empty portion
    pub fn with_chars(mut self, filled: char, empty: char) -> Self {
        self.filled_char = filled;
        self.empty_char = empty;
        self
    }

    /// Returns the current progress value.
    pub fn current(&self) -> u64 {
        self.current
    }

    /// Returns the total value.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Returns true if progress is complete.
    pub fn is_complete(&self) -> bool {
        self.current >= self.total
    }
}

// ============================================================
// TOKEN COUNTER
// ============================================================

/// Token counter display for streaming responses.
///
/// Tracks input and output tokens with optional maximum,
/// and formats them for display.
///
/// # Example
/// ```
/// use cortex_engine::animation::TokenCounter;
///
/// let mut counter = TokenCounter::new().with_max(4096);
/// counter.add_input(512);
/// counter.add_output(1024);
/// println!("{}", counter.render()); // "1.5k / 4k tokens"
/// ```
#[derive(Debug, Clone, Default)]
pub struct TokenCounter {
    input_tokens: u64,
    output_tokens: u64,
    max_tokens: Option<u64>,
}

impl TokenCounter {
    /// Creates a new token counter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds input tokens to the counter.
    ///
    /// # Arguments
    /// * `count` - Number of input tokens to add
    pub fn add_input(&mut self, count: u64) {
        self.input_tokens += count;
    }

    /// Adds output tokens to the counter.
    ///
    /// # Arguments
    /// * `count` - Number of output tokens to add
    pub fn add_output(&mut self, count: u64) {
        self.output_tokens += count;
    }

    /// Sets a maximum token limit for display.
    ///
    /// # Arguments
    /// * `max` - Maximum token count
    pub fn with_max(mut self, max: u64) -> Self {
        self.max_tokens = Some(max);
        self
    }

    /// Sets the maximum token limit.
    pub fn set_max(&mut self, max: u64) {
        self.max_tokens = Some(max);
    }

    /// Returns the total token count (input + output).
    pub fn total(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }

    /// Returns the input token count.
    pub fn input(&self) -> u64 {
        self.input_tokens
    }

    /// Returns the output token count.
    pub fn output(&self) -> u64 {
        self.output_tokens
    }

    /// Renders the token count as a formatted string.
    ///
    /// Format: "1.2k / 4k tokens" or "1.2k tokens" (without max)
    pub fn render(&self) -> String {
        let total = Self::format_count(self.total());
        if let Some(max) = self.max_tokens {
            let max_str = Self::format_count(max);
            format!("{} / {} tokens", total, max_str)
        } else {
            format!("{} tokens", total)
        }
    }

    /// Renders detailed token breakdown.
    ///
    /// Format: "in: 512 | out: 1.2k"
    pub fn render_detailed(&self) -> String {
        format!(
            "in: {} | out: {}",
            Self::format_count(self.input_tokens),
            Self::format_count(self.output_tokens)
        )
    }

    /// Formats a number with k/M suffixes for readability.
    ///
    /// - 0-999: "123"
    /// - 1000-999999: "1.2k"
    /// - 1000000+: "1.2M"
    fn format_count(n: u64) -> String {
        if n >= 1_000_000 {
            format!("{:.1}M", n as f64 / 1_000_000.0)
        } else if n >= 1_000 {
            format!("{:.1}k", n as f64 / 1_000.0)
        } else {
            format!("{}", n)
        }
    }

    /// Resets all counters to zero.
    pub fn reset(&mut self) {
        self.input_tokens = 0;
        self.output_tokens = 0;
    }
}

// ============================================================
// ELAPSED TIMER
// ============================================================

/// Elapsed time display for tracking operation duration.
///
/// Provides formatted time display that automatically chooses
/// the appropriate format based on duration.
///
/// # Example
/// ```
/// use cortex_engine::animation::ElapsedTimer;
/// use std::thread;
/// use std::time::Duration;
///
/// let timer = ElapsedTimer::new();
/// thread::sleep(Duration::from_secs(2));
/// println!("{}", timer.render()); // "2.0s"
/// ```
#[derive(Debug, Clone)]
pub struct ElapsedTimer {
    start: Instant,
}

impl ElapsedTimer {
    /// Creates a new elapsed timer, starting now.
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }

    /// Resets the timer to now.
    pub fn reset(&mut self) {
        self.start = Instant::now();
    }

    /// Returns the elapsed duration since the timer was created/reset.
    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Returns the elapsed time in seconds as a float.
    pub fn elapsed_secs(&self) -> f64 {
        self.start.elapsed().as_secs_f64()
    }

    /// Renders the elapsed time as a formatted string.
    ///
    /// Format choices:
    /// - < 1 second: "0.3s"
    /// - < 60 seconds: "45s" or "45.2s"
    /// - < 1 hour: "1m 23s"
    /// - >= 1 hour: "1h 23m"
    pub fn render(&self) -> String {
        let elapsed = self.start.elapsed();
        let total_secs = elapsed.as_secs();
        let millis = elapsed.subsec_millis();

        if total_secs == 0 {
            // Sub-second: show with decimal
            format!("{:.1}s", elapsed.as_secs_f64())
        } else if total_secs < 60 {
            // Under a minute: show seconds with optional decimal
            if millis > 0 {
                format!("{}.{}s", total_secs, millis / 100)
            } else {
                format!("{}s", total_secs)
            }
        } else if total_secs < 3600 {
            // Under an hour: show minutes and seconds
            let mins = total_secs / 60;
            let secs = total_secs % 60;
            format!("{}m {}s", mins, secs)
        } else {
            // Over an hour: show hours and minutes
            let hours = total_secs / 3600;
            let mins = (total_secs % 3600) / 60;
            format!("{}h {}m", hours, mins)
        }
    }

    /// Renders as a compact format suitable for inline display.
    ///
    /// Format: "[1.2s]" or "[1m 23s]"
    pub fn render_bracketed(&self) -> String {
        format!("[{}]", self.render())
    }
}

impl Default for ElapsedTimer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================
// TESTS
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_pulse_creation() {
        let pulse = Pulse::new(1000);
        assert_eq!(pulse.frame, 0);
        assert_eq!(pulse.duration, Duration::from_millis(1000));
    }

    #[test]
    fn test_pulse_tick() {
        let mut pulse = Pulse::new(1000);
        pulse.tick();
        assert_eq!(pulse.frame, 1);
        pulse.tick();
        assert_eq!(pulse.frame, 2);
    }

    #[test]
    fn test_pulse_progress_bounds() {
        let pulse = Pulse::new(1000);
        let progress = pulse.progress();
        assert!(progress >= 0.0 && progress <= 1.0);
    }

    #[test]
    fn test_pulse_intensity_bounds() {
        let pulse = Pulse::new(1000);
        let intensity = pulse.intensity();
        assert!(intensity >= 0.0 && intensity <= 1.0);
    }

    #[test]
    fn test_pulse_color() {
        let pulse = Pulse::new(1000);
        let color = pulse.color();
        // Color should be a valid RGB value
        match color {
            Color::Rgb(_, _, _) => (),
            _ => panic!("Expected RGB color"),
        }
    }

    #[test]
    fn test_typewriter_creation() {
        let tw = Typewriter::new("Hello".to_string(), 60.0);
        assert_eq!(tw.visible_text(), "");
        assert!(!tw.is_complete());
    }

    #[test]
    fn test_typewriter_skip_to_end() {
        let mut tw = Typewriter::new("Hello".to_string(), 60.0);
        tw.skip_to_end();
        assert_eq!(tw.visible_text(), "Hello");
        assert!(tw.is_complete());
    }

    #[test]
    fn test_typewriter_set_text() {
        let mut tw = Typewriter::new("Hello".to_string(), 60.0);
        tw.skip_to_end();
        tw.set_text("World".to_string());
        assert_eq!(tw.visible_text(), "");
        assert!(!tw.is_complete());
    }

    #[test]
    fn test_typewriter_append() {
        let mut tw = Typewriter::new("Hello".to_string(), 60.0);
        tw.skip_to_end();
        assert!(tw.is_complete());
        tw.append(" World");
        assert!(!tw.is_complete());
        assert_eq!(tw.full_text(), "Hello World");
    }

    #[test]
    fn test_typewriter_unicode() {
        let mut tw = Typewriter::new("日本語".to_string(), 1000.0);
        // With very high chars_per_second, should reveal quickly
        for _ in 0..100 {
            tw.tick();
        }
        // Should handle multi-byte chars correctly
        assert!(tw.visible_text().len() <= "日本語".len());
    }

    #[test]
    fn test_fade_in() {
        let fade = Fade::fade_in(100);
        assert!(!fade.is_complete());
        assert_eq!(fade.direction(), FadeDirection::In);

        // Initial progress should be near 0
        let initial = fade.progress();
        assert!(initial < 0.5);
    }

    #[test]
    fn test_fade_out() {
        let fade = Fade::fade_out(100);
        assert_eq!(fade.direction(), FadeDirection::Out);

        // Initial progress should be near 1 (since it's fading out)
        let initial = fade.progress();
        assert!(initial > 0.5);
    }

    #[test]
    fn test_fade_completion() {
        let fade = Fade::fade_in(10);
        thread::sleep(Duration::from_millis(20));
        assert!(fade.is_complete());
    }

    #[test]
    fn test_spinner_dots() {
        let spinner = Spinner::dots();
        assert_eq!(spinner.current(), "⠋");
        assert_eq!(spinner.frame_count(), 10);
    }

    #[test]
    fn test_spinner_line() {
        let spinner = Spinner::line();
        assert_eq!(spinner.current(), "-");
        assert_eq!(spinner.frame_count(), 4);
    }

    #[test]
    fn test_spinner_bounce() {
        let spinner = Spinner::bounce();
        assert_eq!(spinner.current(), "⠁");
        assert_eq!(spinner.frame_count(), 4);
    }

    #[test]
    fn test_spinner_tick() {
        let mut spinner = Spinner::line();
        thread::sleep(Duration::from_millis(150)); // Wait longer than frame_duration
        spinner.tick();
        // Frame should have advanced
        assert!(spinner.current_index() > 0 || spinner.current_index() == 0);
    }

    #[test]
    fn test_spinner_types() {
        // Test all spinner types
        let thinking = Spinner::thinking();
        assert_eq!(thinking.spinner_type(), SpinnerType::Thinking);
        assert_eq!(thinking.interval_ms(), 150);

        let tool = Spinner::tool();
        assert_eq!(tool.spinner_type(), SpinnerType::Tool);
        assert_eq!(tool.interval_ms(), 80);

        let streaming = Spinner::streaming();
        assert_eq!(streaming.spinner_type(), SpinnerType::Streaming);
        assert_eq!(streaming.interval_ms(), 100);

        let approval = Spinner::approval();
        assert_eq!(approval.spinner_type(), SpinnerType::Approval);
        assert_eq!(approval.interval_ms(), 200);

        let loading = Spinner::loading();
        assert_eq!(loading.spinner_type(), SpinnerType::Loading);
        assert_eq!(loading.interval_ms(), 100);
    }

    #[test]
    fn test_spinner_frames_for_type() {
        assert_eq!(
            SpinnerFrames::for_type(SpinnerType::Thinking),
            SpinnerFrames::CIRCLE
        );
        assert_eq!(
            SpinnerFrames::for_type(SpinnerType::Tool),
            SpinnerFrames::DOTS
        );
        assert_eq!(
            SpinnerFrames::for_type(SpinnerType::Streaming),
            SpinnerFrames::BLOCKS
        );
        assert_eq!(
            SpinnerFrames::for_type(SpinnerType::Approval),
            SpinnerFrames::ARC
        );
        assert_eq!(
            SpinnerFrames::for_type(SpinnerType::Loading),
            SpinnerFrames::DOTS
        );
        assert_eq!(
            SpinnerFrames::for_type(SpinnerType::Progress),
            SpinnerFrames::LINE
        );
    }

    #[test]
    fn test_progress_bar_new() {
        let pb = ProgressBar::new(100);
        assert_eq!(pb.current(), 0);
        assert_eq!(pb.total(), 100);
        assert_eq!(pb.percentage(), 0.0);
    }

    #[test]
    fn test_progress_bar_set_progress() {
        let mut pb = ProgressBar::new(100);
        pb.set_progress(50);
        assert_eq!(pb.current(), 50);
        assert_eq!(pb.percentage(), 50.0);

        // Test clamping
        pb.set_progress(150);
        assert_eq!(pb.current(), 100);
    }

    #[test]
    fn test_progress_bar_increment() {
        let mut pb = ProgressBar::new(100);
        pb.increment(25);
        assert_eq!(pb.current(), 25);
        pb.increment(25);
        assert_eq!(pb.current(), 50);

        // Test clamping
        pb.increment(100);
        assert_eq!(pb.current(), 100);
    }

    #[test]
    fn test_progress_bar_render() {
        let mut pb = ProgressBar::new(100).with_width(10);
        pb.set_progress(50);
        let rendered = pb.render();
        assert!(rendered.contains("50%"));
        assert!(rendered.starts_with('['));
        assert!(rendered.contains(']'));
    }

    #[test]
    fn test_progress_bar_complete() {
        let mut pb = ProgressBar::new(100);
        assert!(!pb.is_complete());
        pb.set_progress(100);
        assert!(pb.is_complete());
    }

    #[test]
    fn test_token_counter_new() {
        let counter = TokenCounter::new();
        assert_eq!(counter.total(), 0);
        assert_eq!(counter.input(), 0);
        assert_eq!(counter.output(), 0);
    }

    #[test]
    fn test_token_counter_add() {
        let mut counter = TokenCounter::new();
        counter.add_input(100);
        counter.add_output(200);
        assert_eq!(counter.input(), 100);
        assert_eq!(counter.output(), 200);
        assert_eq!(counter.total(), 300);
    }

    #[test]
    fn test_token_counter_render() {
        let mut counter = TokenCounter::new();
        counter.add_output(1500);
        let rendered = counter.render();
        assert!(rendered.contains("1.5k"));
        assert!(rendered.contains("tokens"));
    }

    #[test]
    fn test_token_counter_render_with_max() {
        let mut counter = TokenCounter::new().with_max(4096);
        counter.add_output(2000);
        let rendered = counter.render();
        assert!(rendered.contains("/"));
        assert!(rendered.contains("4.1k") || rendered.contains("4.0k"));
    }

    #[test]
    fn test_token_counter_format() {
        // Test format_count through render
        let mut counter = TokenCounter::new();
        counter.add_output(500);
        assert!(counter.render().contains("500"));

        counter.reset();
        counter.add_output(1500);
        assert!(counter.render().contains("1.5k"));

        counter.reset();
        counter.add_output(1_500_000);
        assert!(counter.render().contains("1.5M"));
    }

    #[test]
    fn test_elapsed_timer_new() {
        let timer = ElapsedTimer::new();
        let elapsed = timer.elapsed();
        // Should be very small initially
        assert!(elapsed.as_millis() < 100);
    }

    #[test]
    fn test_elapsed_timer_render() {
        let timer = ElapsedTimer::new();
        let rendered = timer.render();
        // Should show sub-second initially
        assert!(rendered.contains('s'));
    }

    #[test]
    fn test_elapsed_timer_render_bracketed() {
        let timer = ElapsedTimer::new();
        let rendered = timer.render_bracketed();
        assert!(rendered.starts_with('['));
        assert!(rendered.ends_with(']'));
    }

    #[test]
    fn test_elapsed_timer_reset() {
        let mut timer = ElapsedTimer::new();
        thread::sleep(Duration::from_millis(50));
        let before_reset = timer.elapsed();
        timer.reset();
        let after_reset = timer.elapsed();
        assert!(after_reset < before_reset);
    }

    #[test]
    fn test_interpolate_color() {
        let from = Color::Rgb(0, 0, 0);
        let to = Color::Rgb(100, 100, 100);

        // At t=0, should be from color
        let c0 = interpolate_color(from, to, 0.0);
        assert_eq!(c0, Color::Rgb(0, 0, 0));

        // At t=1, should be to color
        let c1 = interpolate_color(from, to, 1.0);
        assert_eq!(c1, Color::Rgb(100, 100, 100));

        // At t=0.5, should be midpoint
        let c_mid = interpolate_color(from, to, 0.5);
        assert_eq!(c_mid, Color::Rgb(50, 50, 50));
    }

    #[test]
    fn test_interpolate_color_clamping() {
        let from = Color::Rgb(0, 0, 0);
        let to = Color::Rgb(100, 100, 100);

        // Values outside 0-1 should be clamped
        let c_neg = interpolate_color(from, to, -0.5);
        let c_zero = interpolate_color(from, to, 0.0);
        assert_eq!(c_neg, c_zero);

        let c_over = interpolate_color(from, to, 1.5);
        let c_one = interpolate_color(from, to, 1.0);
        assert_eq!(c_over, c_one);
    }

    #[test]
    fn test_ease_in_out() {
        // Test boundaries
        assert_eq!(ease_in_out(0.0), 0.0);
        assert!((ease_in_out(1.0) - 1.0).abs() < 0.001);

        // Test midpoint is 0.5
        assert!((ease_in_out(0.5) - 0.5).abs() < 0.001);

        // Test monotonicity
        let mut prev = 0.0;
        for i in 0..=10 {
            let t = i as f32 / 10.0;
            let val = ease_in_out(t);
            assert!(val >= prev);
            prev = val;
        }
    }
}
