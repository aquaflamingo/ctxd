//! Syntax highlighting for code snippets
//!
//! Uses syntect for terminal-based syntax highlighting.

use syntect::easy::HighlightLines;
use syntect::highlighting::{Style, ThemeSet};
use syntect::parsing::SyntaxSet;
use syntect::util::{as_24_bit_terminal_escaped, LinesWithEndings};

/// Syntax highlighter
pub struct SyntaxHighlighter {
    syntax_set: SyntaxSet,
    theme_set: ThemeSet,
}

impl SyntaxHighlighter {
    /// Create a new syntax highlighter
    pub fn new() -> Self {
        Self {
            syntax_set: SyntaxSet::load_defaults_newlines(),
            theme_set: ThemeSet::load_defaults(),
        }
    }

    /// Highlight code and return ANSI-escaped string
    ///
    /// # Arguments
    /// * `code` - Source code to highlight
    /// * `language` - Programming language (e.g., "python", "javascript")
    /// * `start_line` - Starting line number for display
    ///
    /// # Returns
    /// * Highlighted code as a string with ANSI escape codes
    pub fn highlight(&self, code: &str, language: &str, start_line: usize) -> String {
        // Map language names to syntect syntax names
        let syntax_name = Self::map_language(language);

        // Find syntax definition
        let syntax = self.syntax_set
            .find_syntax_by_name(syntax_name)
            .or_else(|| self.syntax_set.find_syntax_by_extension(language))
            .unwrap_or_else(|| self.syntax_set.find_syntax_plain_text());

        // Use Monokai theme (similar to Python Rich's default)
        let theme = &self.theme_set.themes["base16-ocean.dark"];

        let mut highlighter = HighlightLines::new(syntax, theme);
        let mut result = String::new();

        for (i, line) in LinesWithEndings::from(code).enumerate() {
            let line_num = start_line + i;
            let ranges: Vec<(Style, &str)> = highlighter
                .highlight_line(line, &self.syntax_set)
                .unwrap_or_default();

            // Add line number
            result.push_str(&format!("   {:4} │ ", line_num));

            // Add highlighted code
            let escaped = as_24_bit_terminal_escaped(&ranges[..], false);
            result.push_str(&escaped);

            // Ensure newline if not present
            if !line.ends_with('\n') {
                result.push('\n');
            }
        }

        result
    }

    /// Map ctxd language names to syntect syntax names
    fn map_language(language: &str) -> &str {
        match language.to_lowercase().as_str() {
            "javascript" | "js" => "JavaScript",
            "typescript" | "ts" => "TypeScript",
            "python" | "py" => "Python",
            "rust" | "rs" => "Rust",
            "go" => "Go",
            "java" => "Java",
            "c" => "C",
            "cpp" | "c++" | "cxx" => "C++",
            "html" => "HTML",
            "css" => "CSS",
            "json" => "JSON",
            "yaml" | "yml" => "YAML",
            "toml" => "TOML",
            "markdown" | "md" => "Markdown",
            "bash" | "sh" => "Bash",
            "sql" => "SQL",
            _ => "Plain Text",
        }
    }
}

impl Default for SyntaxHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_language_mapping() {
        assert_eq!(SyntaxHighlighter::map_language("python"), "Python");
        assert_eq!(SyntaxHighlighter::map_language("javascript"), "JavaScript");
        assert_eq!(SyntaxHighlighter::map_language("unknown"), "Plain Text");
    }

    #[test]
    fn test_highlighter_creation() {
        let highlighter = SyntaxHighlighter::new();
        assert!(!highlighter.syntax_set.syntaxes().is_empty());
    }
}
