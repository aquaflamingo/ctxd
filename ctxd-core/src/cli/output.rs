//! Output formatting utilities
//!
//! Provides colored terminal output with NO_COLOR support.

use std::io::{self, Write};
use termcolor::{Color, ColorChoice, ColorSpec, StandardStream, WriteColor};

/// Output writer with color support
pub struct ColorWriter {
    stdout: StandardStream,
    stderr: StandardStream,
}

impl ColorWriter {
    /// Create a new color writer
    ///
    /// Respects NO_COLOR environment variable.
    pub fn new() -> Self {
        let color_choice = if std::env::var("NO_COLOR").is_ok() {
            ColorChoice::Never
        } else {
            ColorChoice::Auto
        };

        Self {
            stdout: StandardStream::stdout(color_choice),
            stderr: StandardStream::stderr(color_choice),
        }
    }

    /// Print a success message (green checkmark)
    pub fn success(&mut self, message: &str) -> io::Result<()> {
        self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Green)))?;
        write!(self.stdout, "✓")?;
        self.stdout.reset()?;
        writeln!(self.stdout, " {}", message)
    }

    /// Print an error message (red)
    pub fn error(&mut self, message: &str) -> io::Result<()> {
        self.stderr.set_color(ColorSpec::new().set_fg(Some(Color::Red)))?;
        write!(self.stderr, "Error:")?;
        self.stderr.reset()?;
        writeln!(self.stderr, " {}", message)
    }

    /// Print a warning message (yellow)
    pub fn warning(&mut self, message: &str) -> io::Result<()> {
        self.stderr.set_color(ColorSpec::new().set_fg(Some(Color::Yellow)))?;
        write!(self.stderr, "⚠️ ")?;
        self.stderr.reset()?;
        writeln!(self.stderr, " {}", message)
    }

    /// Print an info message (cyan)
    pub fn info(&mut self, message: &str) -> io::Result<()> {
        self.stdout.set_color(ColorSpec::new().set_fg(Some(Color::Cyan)))?;
        write!(self.stdout, "{}", message)?;
        self.stdout.reset()?;
        writeln!(self.stdout)
    }

    /// Print colored text
    pub fn print_colored(&mut self, text: &str, color: Color) -> io::Result<()> {
        self.stdout.set_color(ColorSpec::new().set_fg(Some(color)))?;
        write!(self.stdout, "{}", text)?;
        self.stdout.reset()
    }

    /// Print normal text
    pub fn print(&mut self, text: &str) -> io::Result<()> {
        write!(self.stdout, "{}", text)
    }

    /// Print normal text with newline
    pub fn println(&mut self, text: &str) -> io::Result<()> {
        writeln!(self.stdout, "{}", text)
    }

    /// Flush stdout
    pub fn flush(&mut self) -> io::Result<()> {
        self.stdout.flush()
    }
}

impl Default for ColorWriter {
    fn default() -> Self {
        Self::new()
    }
}
