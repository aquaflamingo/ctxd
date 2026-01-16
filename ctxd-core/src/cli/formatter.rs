//! Result formatting utilities
//!
//! Provides formatted tables and search result display.

use comfy_table::{Table, Cell, Color, Attribute, ContentArrangement, presets};
use crate::models::IndexStats;
use crate::search::SearchResult;
use crate::cli::syntax::SyntaxHighlighter;

/// Format index statistics as a table
pub fn format_stats_table(stats: &IndexStats) -> String {
    let mut table = Table::new();
    table.load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("Metric").add_attribute(Attribute::Bold).fg(Color::Cyan),
            Cell::new("Value").add_attribute(Attribute::Bold).fg(Color::Green),
        ]);

    table.add_row(vec![
        Cell::new("Total files"),
        Cell::new(stats.total_files.to_string()),
    ]);

    table.add_row(vec![
        Cell::new("Total chunks"),
        Cell::new(stats.total_chunks.to_string()),
    ]);

    table.add_row(vec![
        Cell::new("Index size"),
        Cell::new(format!("{:.2} MB", stats.total_size_bytes as f64 / 1024.0 / 1024.0)),
    ]);

    if let Some(last_indexed) = stats.last_indexed {
        use std::time::{SystemTime, UNIX_EPOCH};
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs_f64();

        let seconds_ago = (now - last_indexed) as i64;
        let time_str = if seconds_ago < 60 {
            format!("{} seconds ago", seconds_ago)
        } else if seconds_ago < 3600 {
            format!("{} minutes ago", seconds_ago / 60)
        } else if seconds_ago < 86400 {
            format!("{} hours ago", seconds_ago / 3600)
        } else {
            format!("{} days ago", seconds_ago / 86400)
        };

        table.add_row(vec![
            Cell::new("Last indexed"),
            Cell::new(time_str),
        ]);
    }

    table.to_string()
}

/// Format language breakdown as a table
pub fn format_language_table(languages: &std::collections::HashMap<String, usize>) -> String {
    if languages.is_empty() {
        return String::new();
    }

    let mut table = Table::new();
    table.load_preset(presets::UTF8_FULL)
        .set_content_arrangement(ContentArrangement::Dynamic)
        .set_header(vec![
            Cell::new("Language").add_attribute(Attribute::Bold).fg(Color::Cyan),
            Cell::new("Files").add_attribute(Attribute::Bold).fg(Color::Green),
        ]);

    let mut lang_vec: Vec<_> = languages.iter().collect();
    lang_vec.sort_by_key(|(_, count)| std::cmp::Reverse(**count));

    for (lang, count) in lang_vec {
        table.add_row(vec![
            Cell::new(lang),
            Cell::new(count.to_string()),
        ]);
    }

    table.to_string()
}

/// Format a search result with syntax highlighting
///
/// # Arguments
/// * `result` - Search result to format
/// * `rank` - Result rank (1-indexed)
/// * `use_syntax_highlighting` - Whether to use syntax highlighting
///
/// # Returns
/// * Formatted string for display
pub fn format_search_result(result: &SearchResult, rank: usize, use_syntax_highlighting: bool) -> String {
    let chunk = &result.chunk;
    let mut output = String::new();

    // Header: rank, file, lines, score
    let header = format!(
        "{}. {}:{}-{} (score: {:.3})",
        rank,
        chunk.path,
        chunk.start_line,
        chunk.end_line,
        result.score
    );
    output.push_str(&header);
    output.push('\n');

    // Metadata: chunk type and name
    if let Some(ref name) = chunk.name {
        output.push_str(&format!("   {}: {}\n", chunk.chunk_type, name));
    }

    output.push_str(&format!("   Language: {}\n\n", chunk.language));

    // Code snippet
    if use_syntax_highlighting {
        let highlighter = SyntaxHighlighter::new();
        let highlighted = highlighter.highlight(&chunk.text, &chunk.language, chunk.start_line);
        output.push_str(&highlighted);
    } else {
        // Plain text with line numbers
        for (i, line) in chunk.text.lines().enumerate() {
            output.push_str(&format!("   {:4} │ {}\n", chunk.start_line + i, line));
        }
    }

    output.push('\n');
    output
}

/// Format search summary
pub fn format_search_summary(count: usize, mode: &str, query: &str) -> String {
    format!("Found {} result(s) for \"{}\" using {} search", count, query, mode)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::CodeChunk;

    #[test]
    fn test_format_stats_table() {
        let mut stats = IndexStats::default();
        stats.total_files = 10;
        stats.total_chunks = 50;
        stats.total_size_bytes = 1024 * 1024; // 1 MB

        let table = format_stats_table(&stats);
        assert!(table.contains("Total files"));
        assert!(table.contains("10"));
        assert!(table.contains("50"));
    }

    #[test]
    fn test_format_search_result() {
        let chunk = CodeChunk {
            vector: vec![],
            text: "def hello():\n    print('world')".to_string(),
            path: "test.py".to_string(),
            start_line: 1,
            end_line: 2,
            chunk_type: "function".to_string(),
            name: Some("hello".to_string()),
            language: "python".to_string(),
            file_hash: "hash1".to_string(),
            indexed_at: 1234567890.0,
            branch: None,
        };

        let result = SearchResult::new(0.95, chunk);
        let formatted = format_search_result(&result, 1, false);

        assert!(formatted.contains("1. test.py:1-2"));
        assert!(formatted.contains("score: 0.950"));
        assert!(formatted.contains("function: hello"));
    }
}
