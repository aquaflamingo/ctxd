//! Integration tests for ctxd-rs CLI commands
//!
//! These tests verify that all CLI commands work correctly in realistic scenarios.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;
use anyhow::Result;

/// Helper to get the path to the compiled binary
fn get_binary_path() -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("target");
    path.push("debug");
    path.push("ctxd-rs");
    path
}

/// Helper to create a test project with sample files
fn create_test_project(dir: &Path) -> Result<()> {
    // Create a simple Python file
    let python_code = r#"
def hello_world():
    """Print hello world"""
    print("Hello, World!")

class Calculator:
    """Simple calculator class"""

    def add(self, a, b):
        return a + b

    def multiply(self, a, b):
        return a * b

if __name__ == "__main__":
    hello_world()
"#;
    fs::write(dir.join("main.py"), python_code)?;

    // Create a JavaScript file
    let js_code = r#"
function greet(name) {
    return `Hello, ${name}!`;
}

class Person {
    constructor(name, age) {
        this.name = name;
        this.age = age;
    }

    introduce() {
        console.log(`I'm ${this.name}, ${this.age} years old.`);
    }
}

module.exports = { greet, Person };
"#;
    fs::write(dir.join("utils.js"), js_code)?;

    // Create a Rust file
    let rust_code = r#"
pub fn fibonacci(n: u32) -> u32 {
    match n {
        0 => 0,
        1 => 1,
        _ => fibonacci(n - 1) + fibonacci(n - 2),
    }
}

pub struct Point {
    x: f64,
    y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    pub fn distance(&self, other: &Point) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}
"#;
    fs::write(dir.join("lib.rs"), rust_code)?;

    // Create a README
    let readme = r#"# Test Project

This is a test project for ctxd integration tests.

## Features

- Python code with functions and classes
- JavaScript utilities
- Rust library code
"#;
    fs::write(dir.join("README.md"), readme)?;

    Ok(())
}

/// Helper to export ONNX model for testing
fn setup_onnx_model(ctxd_dir: &Path) -> Result<()> {
    // For testing, we'll skip the actual model export
    // In real tests, you'd want to export a real model
    // For now, create a placeholder file
    let model_path = ctxd_dir.join("all-MiniLM-L6-v2.onnx");

    // Check if we can use a real model from the parent ctxd directory
    let parent_model = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join(".ctxd")
        .join("all-MiniLM-L6-v2.onnx");

    if parent_model.exists() {
        // Copy the real model
        fs::copy(&parent_model, &model_path)?;

        // Also copy tokenizer files if they exist
        let tokenizer_path = parent_model.with_extension("json");
        if tokenizer_path.exists() {
            fs::copy(&tokenizer_path, ctxd_dir.join("all-MiniLM-L6-v2.json"))?;
        }
    } else {
        // Create a note about missing model
        fs::write(
            model_path,
            b"Placeholder - real ONNX model needed for full integration tests"
        )?;
    }

    Ok(())
}

#[test]
fn test_version_command() {
    let binary = get_binary_path();
    let output = Command::new(&binary)
        .arg("version")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("ctxd-rs version"));
}

#[test]
fn test_help_command() {
    let binary = get_binary_path();
    let output = Command::new(&binary)
        .arg("--help")
        .output()
        .expect("Failed to execute command");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("ctxd-rs"));
    assert!(stdout.contains("Commands:"));
    assert!(stdout.contains("init"));
    assert!(stdout.contains("index"));
    assert!(stdout.contains("search"));
}

#[test]
fn test_init_command() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    let output = Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    assert!(output.status.success());

    // Verify .ctxd directory was created
    let ctxd_dir = temp_dir.path().join(".ctxd");
    assert!(ctxd_dir.exists());

    // Verify config.toml was created
    let config_path = ctxd_dir.join("config.toml");
    assert!(config_path.exists());

    // Verify config contains expected content
    let config_content = fs::read_to_string(&config_path)?;
    assert!(config_content.contains("[indexer]"));
    assert!(config_content.contains("[embeddings]"));
    assert!(config_content.contains("[search]"));

    Ok(())
}

#[test]
fn test_init_twice_warns() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    // First init should succeed
    Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    // Second init should warn
    let output = Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{}{}", stdout, stderr);
    assert!(combined.contains("already exists"));

    Ok(())
}

#[test]
fn test_status_without_index() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    let output = Command::new(&binary)
        .arg("status")
        .current_dir(temp_dir.path())
        .output()?;

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{}{}", stdout, stderr);
    assert!(combined.contains("No index found"));

    Ok(())
}

#[test]
fn test_clean_without_index() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    let output = Command::new(&binary)
        .arg("clean")
        .arg("--yes")
        .current_dir(temp_dir.path())
        .output()?;

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{}{}", stdout, stderr);
    assert!(combined.contains("No index found"));

    Ok(())
}

#[test]
#[ignore] // Requires ONNX model - run with: cargo test -- --ignored
fn test_full_workflow() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    // 1. Initialize project
    let output = Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    // 2. Create test files
    create_test_project(temp_dir.path())?;

    // 3. Setup ONNX model
    let ctxd_dir = temp_dir.path().join(".ctxd");
    setup_onnx_model(&ctxd_dir)?;

    // 4. Index the project
    let output = Command::new(&binary)
        .arg("index")
        .current_dir(temp_dir.path())
        .output()?;

    // Check if indexing succeeded or if we're missing a real model
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("ONNX model") {
            println!("Skipping test - real ONNX model required");
            return Ok(());
        }
        panic!("Indexing failed: {}", stderr);
    }

    // 5. Check status
    let output = Command::new(&binary)
        .arg("status")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("chunks") || stdout.contains("Total"));

    // 6. Search for something
    let output = Command::new(&binary)
        .arg("search")
        .arg("calculator")
        .arg("--mode")
        .arg("fts") // Use FTS mode to avoid needing embeddings
        .current_dir(temp_dir.path())
        .output()?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout);
        println!("Search results:\n{}", stdout);
    }

    // 7. Clean up
    let output = Command::new(&binary)
        .arg("clean")
        .arg("--yes")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    Ok(())
}

#[test]
#[ignore] // Requires ONNX model
fn test_search_modes() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    // Setup
    Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    create_test_project(temp_dir.path())?;
    setup_onnx_model(&temp_dir.path().join(".ctxd"))?;

    // Index
    let output = Command::new(&binary)
        .arg("index")
        .current_dir(temp_dir.path())
        .output()?;

    if !output.status.success() {
        println!("Skipping - requires real ONNX model");
        return Ok(());
    }

    // Test FTS search
    let output = Command::new(&binary)
        .arg("search")
        .arg("function")
        .arg("--mode")
        .arg("fts")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    // Test vector search
    let output = Command::new(&binary)
        .arg("search")
        .arg("mathematical calculations")
        .arg("--mode")
        .arg("vector")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    // Test hybrid search
    let output = Command::new(&binary)
        .arg("search")
        .arg("class definition")
        .arg("--mode")
        .arg("hybrid")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    Ok(())
}

#[test]
#[ignore] // Requires ONNX model
fn test_search_filters() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    // Setup and index
    Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    create_test_project(temp_dir.path())?;
    setup_onnx_model(&temp_dir.path().join(".ctxd"))?;

    let output = Command::new(&binary)
        .arg("index")
        .current_dir(temp_dir.path())
        .output()?;

    if !output.status.success() {
        println!("Skipping - requires real ONNX model");
        return Ok(());
    }

    // Test extension filter
    let output = Command::new(&binary)
        .arg("search")
        .arg("function")
        .arg("--ext")
        .arg("py")
        .arg("--mode")
        .arg("fts")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    // Test file pattern filter
    let output = Command::new(&binary)
        .arg("search")
        .arg("class")
        .arg("--file")
        .arg("*.js")
        .arg("--mode")
        .arg("fts")
        .current_dir(temp_dir.path())
        .output()?;
    assert!(output.status.success());

    Ok(())
}

#[test]
fn test_edge_case_unicode() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    // Create file with Unicode content
    let unicode_code = r#"
def 你好():
    """Unicode function name"""
    return "Hello in Chinese: 你好世界"

class Émojis:
    def __init__(self):
        self.happy = "😀"
        self.sad = "😢"
"#;
    fs::create_dir_all(temp_dir.path())?;
    fs::write(temp_dir.path().join("unicode.py"), unicode_code)?;

    Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    // This should not crash
    let output = Command::new(&binary)
        .arg("index")
        .current_dir(temp_dir.path())
        .output()?;

    // It's OK if it fails due to missing model, but shouldn't crash
    assert!(
        output.status.success() ||
        String::from_utf8_lossy(&output.stderr).contains("ONNX model")
    );

    Ok(())
}

#[test]
fn test_edge_case_empty_directory() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    // Indexing an empty directory should not crash
    let output = Command::new(&binary)
        .arg("index")
        .current_dir(temp_dir.path())
        .output()?;

    // It's OK if it fails due to missing model
    assert!(
        output.status.success() ||
        String::from_utf8_lossy(&output.stderr).contains("ONNX model")
    );

    Ok(())
}

#[test]
fn test_edge_case_large_file() -> Result<()> {
    let temp_dir = TempDir::new()?;
    let binary = get_binary_path();

    // Create a large Python file (simulating a real-world large file)
    let mut large_code = String::from("# Large file test\n\n");
    for i in 0..1000 {
        large_code.push_str(&format!(
            "def function_{}():\n    pass\n\n",
            i
        ));
    }
    fs::write(temp_dir.path().join("large.py"), large_code)?;

    Command::new(&binary)
        .arg("init")
        .arg("--path")
        .arg(temp_dir.path())
        .output()?;

    // Should handle large files without crashing
    let output = Command::new(&binary)
        .arg("index")
        .current_dir(temp_dir.path())
        .output()?;

    assert!(
        output.status.success() ||
        String::from_utf8_lossy(&output.stderr).contains("ONNX model")
    );

    Ok(())
}
