//! Command implementations

use std::path::Path;
use std::fs;
use std::io::{self, Write};
use anyhow::{Result, Context, bail};
use ordered_float::OrderedFloat;

use crate::config::Config;
use crate::embeddings::EmbeddingModel;
use crate::indexer::IndexingPipeline;
use crate::storage::{VectorStorage, tantivy_store::TantivyStorage};
use crate::search::{SearchEngine, SearchQuery, SearchMode, SearchFilters};

use super::args::Commands;
use super::output::ColorWriter;
use super::formatter::{format_stats_table, format_language_table, format_search_result};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Execute a CLI command
pub fn execute_command(command: Commands) -> Result<()> {
    match command {
        Commands::Init { path } => cmd_init(&path),
        Commands::Index { path, force, branch, serial } => cmd_index(&path, force, branch, serial),
        Commands::Search {
            query,
            limit,
            file,
            branch,
            extensions,
            directories,
            chunk_types,
            languages,
            mode,
            no_dedup,
            expand,
            min_score,
        } => cmd_search(
            &query,
            limit,
            file,
            branch,
            extensions,
            directories,
            chunk_types,
            languages,
            mode,
            !no_dedup,
            expand,
            min_score,
        ),
        Commands::Status => cmd_status(),
        Commands::Clean { yes } => cmd_clean(yes),
        Commands::Health => cmd_health(),
        Commands::Version => cmd_version(),
    }
}

/// Initialize ctxd in the current project
fn cmd_init(path: &Path) -> Result<()> {
    let mut writer = ColorWriter::new();
    let project_root = path.canonicalize()
        .with_context(|| format!("Failed to resolve path: {}", path.display()))?;

    // Create .ctxd directory
    let ctxd_dir = project_root.join(".ctxd");
    if ctxd_dir.exists() {
        writer.warning(&format!(".ctxd directory already exists at {}", ctxd_dir.display()))?;
        return Ok(());
    }

    fs::create_dir_all(&ctxd_dir)
        .with_context(|| format!("Failed to create .ctxd directory at {}", ctxd_dir.display()))?;

    // Create default config file
    let config_path = ctxd_dir.join("config.toml");
    let config_content = r#"# ctxd configuration

[indexer]
exclude = [
    "node_modules",
    "*.min.js",
    "dist",
    "build",
    ".venv",
    "venv",
    "__pycache__",
    "*.pyc",
    ".git",
    ".ctxd",
    ".ctxcache",
]
max_file_size = 1048576  # 1MB
max_chunk_size = 500
chunk_overlap = 50

[embeddings]
model = "all-MiniLM-L6-v2"
batch_size = 32

[search]
default_limit = 10
min_score = 0.3

# Hybrid search
mode = "hybrid"           # "vector", "fts", or "hybrid"
fts_weight = 0.5          # BM25 weight for hybrid mode (0.0-1.0)

# Result enhancement
deduplicate = true        # Remove overlapping chunks from same file
overlap_threshold = 0.5   # Overlap percentage threshold (0.0-1.0)
expand_context = false    # Include surrounding lines from source files
context_lines_before = 3  # Lines to include before chunk
context_lines_after = 3   # Lines to include after chunk
recency_weight = 0.1      # Recency boost for tie-breaking (0.0-1.0)

[git]
# Enable git integration (branch tracking)
enabled = true

# Auto-cleanup deleted files on re-index
cleanup_deleted = true

# Support nested .gitignore files
nested_gitignore = true
"#;

    fs::write(&config_path, config_content)
        .with_context(|| format!("Failed to write config file at {}", config_path.display()))?;

    writer.success(&format!("Initialized ctxd at {}", project_root.display()))?;
    writer.success(&format!("Created config at {}", config_path.display()))?;
    writer.println("\nNext steps:")?;
    writer.println("  1. Run 'ctxd index' to index your codebase")?;
    writer.println("  2. Run 'ctxd search <query>' to search your code")?;

    Ok(())
}

/// Index a codebase for semantic search
fn cmd_index(path: &Path, force: bool, branch: Option<String>, serial: bool) -> Result<()> {
    let index_path = path.canonicalize()
        .with_context(|| format!("Path does not exist: {}", path.display()))?;

    // Determine project root
    let project_root = if index_path.is_file() {
        std::env::current_dir()?
    } else {
        index_path.clone()
    };

    // Initialize components
    let config_path = project_root.join(".ctxd").join("config.toml");
    let mut config = Config::from_file_or_default(&config_path);

    // Override parallel setting if --serial flag is used
    if serial {
        config.performance.parallel_enabled = false;
    }

    // Get ONNX model path from config
    let model_name = config.embeddings.model.clone();
    let model_path = project_root.join(".ctxd").join(format!("{}.onnx", model_name));

    if !model_path.exists() {
        bail!(
            "ONNX model not found at {}. Please export the model first:\n  \
            python ctxd-core/tools/export_model_to_onnx.py",
            model_path.display()
        );
    }

    let embeddings = EmbeddingModel::new(&model_path)?;

    // Initialize storage (Tantivy)
    let db_path = project_root.join(".ctxd");
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    // Initialize indexer
    let mut indexer = IndexingPipeline::new(
        config,
        Box::new(storage),
        embeddings,
    );

    let mut writer = ColorWriter::new();
    writer.info(&format!("Indexing {}...", index_path.display()))?;

    // Index
    let stats = indexer.index_path(&index_path, force, branch)?;

    writer.println("")?;
    writer.success("Indexing complete!")?;
    writer.println("")?;
    writer.println(&stats.to_string())?;

    Ok(())
}

/// Search the indexed codebase semantically
fn cmd_search(
    query: &str,
    limit: usize,
    file_pattern: Option<String>,
    branch: Option<String>,
    extensions: Vec<String>,
    directories: Vec<String>,
    chunk_types: Vec<String>,
    languages: Vec<String>,
    mode: Option<String>,
    deduplicate: bool,
    expand: bool,
    min_score: Option<f32>,
) -> Result<()> {
    let project_root = std::env::current_dir()?;
    let db_path = project_root.join(".ctxd");

    if !db_path.exists() {
        bail!("No index found. Run 'ctxd index' first.");
    }

    // Initialize components
    let config_path = db_path.join("config.toml");
    let config = Config::from_file_or_default(&config_path);

    // Get ONNX model path
    let model_name = config.embeddings.model.clone();
    let model_path = db_path.join(format!("{}.onnx", model_name));

    if !model_path.exists() {
        bail!(
            "ONNX model not found at {}. Please export the model first.",
            model_path.display()
        );
    }

    let embeddings = EmbeddingModel::new(&model_path)?;
    let storage = TantivyStorage::new(&db_path, "chunks")?;

    // Determine search mode
    let search_mode_str = mode.as_deref().unwrap_or(&config.search.mode);
    let search_mode = match search_mode_str {
        "vector" => SearchMode::Vector,
        "fts" => SearchMode::Fts,
        "hybrid" => SearchMode::Hybrid {
            fts_weight: OrderedFloat(config.search.fts_weight),
        },
        _ => bail!("Invalid search mode: {}", search_mode_str),
    };

    // Show search info
    let mode_desc = match search_mode {
        SearchMode::Vector => "semantic (vector)",
        SearchMode::Fts => "keyword (BM25)",
        SearchMode::Hybrid { .. } => "hybrid (vector + keyword)",
    };
    println!("Searching ({}):\n  \"{}\"\n", mode_desc, query);

    // Generate query embedding if needed
    let query_vector = if matches!(search_mode, SearchMode::Vector | SearchMode::Hybrid { .. }) {
        Some(embeddings.embed_text(query)?)
    } else {
        None
    };

    // Prepare search query
    let search_query = SearchQuery {
        text: query.to_string(),
        mode: search_mode,
        limit,
        filters: SearchFilters {
            file_pattern,
            branch,
            extensions,
            directories,
            chunk_types,
            languages,
            min_score: min_score.or(Some(config.search.min_score)),
        },
        deduplicate,
        expand_context: expand,
        context_lines_before: config.search.context_lines_before,
        context_lines_after: config.search.context_lines_after,
    };

    // Search
    let engine = SearchEngine::new(&storage as &dyn VectorStorage);
    let results = engine.search(&search_query, query_vector.as_deref())?;

    let mut writer = ColorWriter::new();

    if results.is_empty() {
        writer.warning("No results found.")?;
        return Ok(());
    }

    // Check if syntax highlighting should be used (disable if NO_COLOR is set)
    let use_highlighting = std::env::var("NO_COLOR").is_err();

    // Display results with syntax highlighting
    for (i, result) in results.iter().enumerate() {
        let formatted = format_search_result(result, i + 1, use_highlighting);
        writer.print(&formatted)?;
    }

    writer.println("")?;
    writer.success(&format!("Found {} result(s)", results.len()))?;

    Ok(())
}

/// Show indexing statistics
fn cmd_status() -> Result<()> {
    let project_root = std::env::current_dir()?;
    let db_path = project_root.join(".ctxd");

    let mut writer = ColorWriter::new();

    if !db_path.exists() {
        writer.warning("No index found. Run 'ctxd index' to create one.")?;
        return Ok(());
    }

    let storage = TantivyStorage::new(&db_path, "chunks")?;
    let stats = storage.get_stats()?;

    // Print formatted statistics table
    writer.println(&format_stats_table(&stats))?;

    // Print language breakdown table if available
    if !stats.languages.is_empty() {
        writer.println("")?;
        writer.println(&format_language_table(&stats.languages))?;
    }

    Ok(())
}

/// Remove all indexed data
fn cmd_clean(skip_confirm: bool) -> Result<()> {
    let project_root = std::env::current_dir()?;
    let data_path = project_root.join(".ctxd").join("data.lance");

    let mut writer = ColorWriter::new();

    if !data_path.exists() {
        writer.warning("No index found.")?;
        return Ok(());
    }

    // Confirmation prompt
    if !skip_confirm {
        print!("Are you sure you want to delete all indexed data? [y/N] ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;

        if !input.trim().eq_ignore_ascii_case("y") {
            writer.info("Cancelled.")?;
            return Ok(());
        }
    }

    // Remove the data directory
    fs::remove_dir_all(&data_path)
        .with_context(|| format!("Failed to remove index data at {}", data_path.display()))?;

    writer.success("Cleared all indexed data.")?;

    Ok(())
}

/// Check system health and configuration
fn cmd_health() -> Result<()> {
    use comfy_table::{Table, Cell, Color};

    let mut writer = ColorWriter::new();
    let project_root = std::env::current_dir()?;
    let db_path = project_root.join(".ctxd");

    writer.info("ctxd Health Check\n")?;

    let mut table = Table::new();
    table
        .set_header(vec![
            Cell::new("Component").fg(Color::Cyan),
            Cell::new("Status").fg(Color::Cyan),
            Cell::new("Details").fg(Color::Cyan),
        ]);

    // Check 1: .ctxd directory
    let ctxd_exists = db_path.exists();
    let ctxd_status = if ctxd_exists { "✓ OK" } else { "✗ MISSING" };
    let ctxd_details = if ctxd_exists {
        format!("Found at {}", db_path.display())
    } else {
        "Run 'ctxd init' to initialize".to_string()
    };
    table.add_row(vec!["ctxd directory", ctxd_status, &ctxd_details]);

    // Check 2: Configuration
    let config_path = db_path.join("config.toml");
    let config_exists = config_path.exists();
    let config_status = if config_exists { "✓ OK" } else { "✗ MISSING" };
    let config_details = if config_exists {
        format!("Found at {}", config_path.display())
    } else {
        "Missing config.toml".to_string()
    };
    table.add_row(vec!["Configuration", config_status, &config_details]);

    // Check 3: Storage/Database
    if ctxd_exists {
        match TantivyStorage::new(&db_path, "chunks") {
            Ok(storage) => {
                match storage.get_stats() {
                    Ok(stats) => {
                        table.add_row(vec![
                            "Database",
                            "✓ OK",
                            &format!("{} chunks indexed", stats.total_chunks),
                        ]);
                    }
                    Err(e) => {
                        table.add_row(vec![
                            "Database",
                            "✗ ERROR",
                            &format!("Failed to read stats: {}", e),
                        ]);
                    }
                }
            }
            Err(e) => {
                table.add_row(vec![
                    "Database",
                    "✗ ERROR",
                    &format!("Failed to open: {}", e),
                ]);
            }
        }
    } else {
        table.add_row(vec![
            "Database",
            "⊘ N/A",
            "No index found",
        ]);
    }

    // Check 4: Embedding Model
    if ctxd_exists && config_exists {
        let config = Config::from_file_or_default(&config_path);
        let model_name = config.embeddings.model.clone();
        let model_path = db_path.join(format!("{}.onnx", model_name));

        if model_path.exists() {
            match EmbeddingModel::new(&model_path) {
                Ok(model) => {
                    table.add_row(vec![
                        "Embedding Model",
                        "✓ OK",
                        &format!("Model: {} (dim={})", model_name, model.dimension()),
                    ]);
                }
                Err(e) => {
                    table.add_row(vec![
                        "Embedding Model",
                        "✗ ERROR",
                        &format!("Failed to load: {}", e),
                    ]);
                }
            }
        } else {
            table.add_row(vec![
                "Embedding Model",
                "✗ MISSING",
                &format!("Model not found: {}", model_path.display()),
            ]);
        }
    } else {
        table.add_row(vec![
            "Embedding Model",
            "⊘ N/A",
            "No configuration found",
        ]);
    }

    // Check 5: Disk Space
    use std::fs::metadata;
    if let Ok(meta) = metadata(&project_root) {
        // Simple check - just verify we can read directory
        table.add_row(vec![
            "Project Root",
            "✓ OK",
            &format!("Accessible: {}", project_root.display()),
        ]);
    } else {
        table.add_row(vec![
            "Project Root",
            "✗ ERROR",
            &format!("Cannot access: {}", project_root.display()),
        ]);
    }

    // Check 6: Rust/System info
    table.add_row(vec![
        "Version",
        "✓ OK",
        &format!("ctxd {}", VERSION),
    ]);

    println!("{}", table);

    // Summary
    writer.info("\nSystem Status: ")?;
    if ctxd_exists && config_exists {
        writer.success("Ready for indexing and search")?;
    } else if !ctxd_exists {
        writer.warning("Not initialized. Run 'ctxd init' to get started.")?;
    } else {
        writer.warning("Partially configured. Check issues above.")?;
    }

    Ok(())
}

/// Show ctxd version
fn cmd_version() -> Result<()> {
    println!("ctxd version {}", VERSION);
    Ok(())
}
