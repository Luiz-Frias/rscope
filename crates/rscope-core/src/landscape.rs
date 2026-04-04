//! Module landscape builder — walks a directory tree, parses source files,
//! and produces a structural overview with symbol counts and cross-module edges.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::callgraph::walk_project_files;
use crate::error::RscopeError;
use crate::imports;
use crate::parser::lang::detect_language;
use crate::parser::provider::TreeSitterProvider;
use crate::symbols::SymbolKind;

/// Entry in the landscape tree (mirrors rscope_format::LandscapeEntry).
#[derive(Debug, Clone)]
pub struct LandscapeNode {
    pub path: String,
    pub is_dir: bool,
    pub pub_functions: usize,
    pub modules: usize,
    pub symbols: Vec<String>,
    pub children: Vec<LandscapeNode>,
}

/// Result of a landscape scan.
#[derive(Debug, Clone)]
pub struct LandscapeScan {
    pub root: String,
    pub total_modules: usize,
    pub total_functions: usize,
    pub entries: Vec<LandscapeNode>,
    pub cross_module_edges: Vec<(String, String, usize)>,
}

/// Build a directory landscape by scanning source files for exported symbols and import relationships.
///
/// Traverses `root` up to `max_depth`, collects per-file exported symbols and public function counts, constructs a tree of `LandscapeNode` entries for directories and files, and aggregates cross-module import edges into `(from_module, to_module, count)` tuples.
///
/// # Returns
///
/// `Ok(LandscapeScan)` containing the scanned `root`, totals (`total_modules`, `total_functions`), `entries` (directory/file tree), and `cross_module_edges`; `Err(RscopeError)` if the operation fails.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// let scan = build_landscape(Path::new("."), 2).unwrap();
/// assert!(!scan.root.is_empty());
/// ```
pub fn build_landscape(
    root: &Path,
    max_depth: usize,
) -> Result<LandscapeScan, RscopeError> {
    let provider = TreeSitterProvider::new();

    // Collect per-file symbol info
    let mut file_symbols: HashMap<PathBuf, Vec<FileSymbolInfo>> = HashMap::new();
    let mut import_edges: Vec<(String, String)> = Vec::new();

    for file_path in walk_project_files(root) {
        let lang = match detect_language(&file_path) {
            Some(l) => l,
            None => continue,
        };

        // Extract symbols
        match provider.list_symbols(&file_path) {
            Ok(symbols) => {
                let infos: Vec<FileSymbolInfo> = symbols
                    .iter()
                    .map(|s| FileSymbolInfo {
                        name: s.name.clone(),
                        kind: s.kind.clone(),
                        exported: s.exported,
                    })
                    .collect();
                file_symbols.insert(file_path.clone(), infos);
            }
            Err(e) => {
                log::debug!("failed to list symbols for {}: {e}", file_path.display());
            }
        }

        // Extract import edges for cross-module detection
        match std::fs::read_to_string(&file_path) {
            Ok(tree_and_source) => {
                let mut parser = tree_sitter::Parser::new();
                let grammar = crate::parser::lang::grammar_for(lang);
                if parser.set_language(&grammar).is_ok() {
                    if let Some(tree) = parser.parse(&tree_and_source, None) {
                        let block = imports::parse_imports(&tree_and_source, &tree, lang);
                        let from_mod = module_name(root, &file_path);
                        for imp in &block.imports {
                            let to_mod = first_segment(&imp.module_path);
                            if !to_mod.is_empty() && to_mod != from_mod {
                                import_edges.push((from_mod.clone(), to_mod));
                            }
                        }
                    }
                }
            }
            Err(e) => {
                log::debug!("failed to read imports for {}: {e}", file_path.display());
            }
        }
    }

    // Build directory tree
    let root_str = root.display().to_string();
    let entries = build_tree(root, root, &file_symbols, 0, max_depth);

    // Count totals
    let total_functions = count_functions(&entries);
    let total_modules = count_modules(&entries);

    // Aggregate import edges into (from, to, count)
    let mut edge_counts: HashMap<(String, String), usize> = HashMap::new();
    for (from, to) in import_edges {
        *edge_counts.entry((from, to)).or_default() += 1;
    }
    let cross_module_edges: Vec<(String, String, usize)> = edge_counts
        .into_iter()
        .map(|((f, t), c)| (f, t, c))
        .collect();

    Ok(LandscapeScan {
        root: root_str,
        total_modules,
        total_functions,
        entries,
        cross_module_edges,
    })
}

#[derive(Clone)]
struct FileSymbolInfo {
    name: String,
    kind: SymbolKind,
    exported: bool,
}

/// Builds a directory/file landscape for `dir` up to `max_depth`.
///
/// Traverses the directory and returns a vector of `LandscapeNode` entries representing subdirectories and source files. Directory nodes are omitted when empty or when their name is hidden or a known build directory (e.g., `.*/target`, `node_modules`). File nodes are included only when a language is detected; their `pub_functions` reflects exported functions/methods and displayed `symbols` are capped at 5.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// use std::collections::HashMap;
///
/// // Build a single-level landscape for the current directory.
/// let entries = build_tree(Path::new("."), Path::new("."), &HashMap::new(), 0, 1);
/// // Entries will be a Vec<LandscapeNode>.
/// assert!(entries.iter().all(|e| !e.path.is_empty()));
/// ```
fn build_tree(
    project_root: &Path,
    dir: &Path,
    file_symbols: &HashMap<PathBuf, Vec<FileSymbolInfo>>,
    current_depth: usize,
    max_depth: usize,
) -> Vec<LandscapeNode> {
    if current_depth >= max_depth {
        return vec![];
    }

    let mut entries: Vec<LandscapeNode> = Vec::new();
    let mut dir_entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).collect(),
        Err(_) => return vec![],
    };
    dir_entries.sort_by_key(|e| e.file_name());

    for entry in dir_entries {
        let path = entry.path();
        let name = path
            .strip_prefix(project_root)
            .unwrap_or(&path)
            .display()
            .to_string();

        if path.is_dir() {
            let dir_name = path.file_name().unwrap_or_default().to_string_lossy();
            // Skip hidden/build dirs
            if dir_name.starts_with('.') || dir_name == "target" || dir_name == "node_modules" {
                continue;
            }

            let children = build_tree(project_root, &path, file_symbols, current_depth + 1, max_depth);
            if children.is_empty() {
                continue; // Skip empty dirs
            }

            let pub_fns = count_functions(&children);
            let mods = children.iter().filter(|c| c.is_dir).count();

            entries.push(LandscapeNode {
                path: name,
                is_dir: true,
                pub_functions: pub_fns,
                modules: mods,
                symbols: vec![],
                children,
            });
        } else if detect_language(&path).is_some() {
            let syms = file_symbols.get(&path).cloned().unwrap_or_default();
            let pub_fns = syms
                .iter()
                .filter(|s| {
                    s.exported
                        && matches!(s.kind, SymbolKind::Function | SymbolKind::Method)
                })
                .count();
            let symbol_names: Vec<String> = syms
                .iter()
                .filter(|s| {
                    matches!(
                        s.kind,
                        SymbolKind::Function | SymbolKind::Method | SymbolKind::Struct | SymbolKind::Enum
                    )
                })
                .take(5) // Cap at 5 to keep output compact
                .map(|s| s.name.clone())
                .collect();

            entries.push(LandscapeNode {
                path: name,
                is_dir: false,
                pub_functions: pub_fns,
                modules: 0,
                symbols: symbol_names,
                children: vec![],
            });
        }
    }

    entries
}

/// Returns the top-level module directory name for `file` relative to `root`.
///
/// If `file` has no parent or is not located under `root`, returns an empty string.
///
/// # Examples
///
/// ```
/// use std::path::Path;
/// let root = Path::new("/project");
/// let file = Path::new("/project/crate/src/lib.rs");
/// assert_eq!(module_name(root, file), "crate");
/// ```
fn module_name(root: &Path, file: &Path) -> String {
    file.parent()
        .and_then(|p| p.strip_prefix(root).ok())
        .and_then(|p| p.components().next())
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Extracts the first segment from an import path using common separators (`::`, `/`, `.`).
///
/// Returns the first non-empty segment encountered, or the original string if no separator is present.
///
/// # Examples
///
/// ```
/// assert_eq!(first_segment("crate::module::item"), "crate");
/// assert_eq!(first_segment("foo/bar/baz"), "foo");
/// assert_eq!(first_segment("org.example.pkg"), "org");
/// assert_eq!(first_segment("single"), "single");
/// ```
fn first_segment(import_path: &str) -> String {
    import_path
        .split("::")
        .next()
        .unwrap_or(import_path)
        .split('/')
        .next()
        .unwrap_or(import_path)
        .split('.')
        .next()
        .unwrap_or(import_path)
        .to_string()
}

/// Count the total number of public functions contained in the given landscape entries and their descendants.
///
/// # Examples
///
/// ```
/// use rscope_core::landscape::LandscapeNode;
/// use rscope_core::landscape::count_functions;
///
/// let entries = vec![
///     LandscapeNode {
///         path: "file1.rs".into(),
///         is_dir: false,
///         pub_functions: 3,
///         modules: 0,
///         symbols: vec![],
///         children: vec![],
///     },
///     LandscapeNode {
///         path: "dir".into(),
///         is_dir: true,
///         pub_functions: 0,
///         modules: 0,
///         symbols: vec![],
///         children: vec![LandscapeNode {
///             path: "file2.rs".into(),
///             is_dir: false,
///             pub_functions: 2,
///             modules: 0,
///             symbols: vec![],
///             children: vec![],
///         }],
///     },
/// ];
///
/// assert_eq!(count_functions(&entries), 5);
/// ```
fn count_functions(entries: &[LandscapeNode]) -> usize {
    entries.iter().map(|e| {
        if e.is_dir {
            count_functions(&e.children)
        } else {
            e.pub_functions
        }
    }).sum()
}

/// Counts directory nodes in a landscape tree recursively, treating each directory as one module.
///
/// Returns the total number of modules (directory nodes) present in `entries`, including nested directories.
///
/// # Examples
///
/// ```
/// # use rscope_core::landscape::LandscapeNode;
/// # use rscope_core::landscape::count_modules;
/// let tree = vec![
///     LandscapeNode {
///         path: "root".into(),
///         is_dir: true,
///         pub_functions: 0,
///         modules: 0,
///         symbols: vec![],
///         children: vec![
///             LandscapeNode {
///                 path: "root/file.rs".into(),
///                 is_dir: false,
///                 pub_functions: 0,
///                 modules: 0,
///                 symbols: vec![],
///                 children: vec![],
///             }
///         ],
///     }
/// ];
/// assert_eq!(count_modules(&tree), 1);
/// ```
fn count_modules(entries: &[LandscapeNode]) -> usize {
    entries.iter().map(|e| {
        if e.is_dir {
            1 + count_modules(&e.children)
        } else {
            0
        }
    }).sum()
}