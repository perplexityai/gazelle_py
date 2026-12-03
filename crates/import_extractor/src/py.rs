// py.rs -- ruff-based Python import extractor.
//
// Parses Python files with ruff_python_parser and walks the AST to collect:
// - Import statements (import X, from X import Y)
// - Gazelle annotation comments (like # gazelle:ignore)
// - __main__ detection (if __name__ == "__main__":)
//
// Output matches the Go-side PyFileOutput/PyModule structs exactly so that
// downstream gazelle code (annotation parsing, dependency resolution) requires
// zero translation beyond the wire format.

use ruff_python_ast::{self as ast, Expr, Stmt};
use ruff_python_parser::{Mode, parse_unchecked};
use ruff_text_size::Ranged;

/// A parsed Python module import.
#[derive(Debug, Clone, PartialEq)]
pub struct PyModule {
    pub name: String,
    pub lineno: u32,
    pub filepath: String,
    pub from: String,
    pub type_checking_only: bool,
}

/// Output from parsing a single Python file.
#[derive(Debug, Clone)]
pub struct PyFileOutput {
    pub file_name: String,
    pub modules: Vec<PyModule>,
    pub comments: Vec<String>,
    pub has_main: bool,
    /// True iff the parsed AST has no top-level code — i.e. the file is
    /// whitespace, comments, or a module docstring only. `pass`, imports, and
    /// assignments count as code. Drives `python_skip_empty_init` on the Go
    /// side.
    pub is_empty: bool,
}

/// Extract imports from a Python file on disk.
pub fn extract_imports_from_file(abs_path: &str, rel_path: &str) -> Result<PyFileOutput, String> {
    let source =
        std::fs::read_to_string(abs_path).map_err(|e| format!("Failed to read {abs_path}: {e}"))?;
    Ok(extract_imports(&source, rel_path))
}

/// Extract imports, Gazelle annotation comments, and main detection from Python source code.
///
/// For malformed files, ruff performs error recovery and produces a partial AST.
/// We extract imports from whatever the parser could recover, which is the right
/// behavior for gazelle: partially-edited files during development still get
/// their valid imports resolved.
pub fn extract_imports(source: &str, rel_filepath: &str) -> PyFileOutput {
    let parsed = parse_unchecked(source, Mode::Module.into());
    let module = parsed.into_syntax();

    let stmts = match module {
        ast::Mod::Module(m) => m.body,
        ast::Mod::Expression(_) => return empty_output(rel_filepath),
    };

    let is_empty = is_empty_module_body(&stmts);

    let mut modules = Vec::new();
    let mut has_main = false;
    let locator = SourceLocator::new(source);

    extract_from_stmts(
        &stmts,
        &locator,
        rel_filepath,
        false,
        &mut modules,
        &mut has_main,
    );

    let comments = extract_annotation_comments(source);

    PyFileOutput {
        file_name: rel_filepath.to_string(),
        modules,
        comments,
        has_main,
        is_empty,
    }
}

fn is_empty_module_body(stmts: &[Stmt]) -> bool {
    stmts.is_empty()
        || matches!(
            stmts,
            [Stmt::Expr(expr_stmt)] if matches!(expr_stmt.value.as_ref(), Expr::StringLiteral(_))
        )
}

fn extract_from_stmts(
    stmts: &[Stmt],
    locator: &SourceLocator,
    rel_filepath: &str,
    in_type_checking: bool,
    modules: &mut Vec<PyModule>,
    has_main: &mut bool,
) {
    for stmt in stmts {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    let name = alias.name.as_str();
                    if name.starts_with('.') {
                        continue;
                    }
                    let lineno = locator.line_number(alias.range().start());
                    modules.push(PyModule {
                        name: name.to_string(),
                        lineno,
                        filepath: rel_filepath.to_string(),
                        from: String::new(),
                        type_checking_only: in_type_checking,
                    });
                }
            }
            Stmt::ImportFrom(import_from) => {
                let level = import_from.level;
                let module_name = import_from
                    .module
                    .as_ref()
                    .map(|m| m.as_str())
                    .unwrap_or("");

                let from_prefix = if level > 0 {
                    let dots = ".".repeat(level as usize);
                    if module_name.is_empty() {
                        dots
                    } else {
                        format!("{dots}{module_name}")
                    }
                } else {
                    module_name.to_string()
                };

                // Skip bare relative imports: "from . import X", "from .. import X", etc.
                if level > 0 && module_name.is_empty() {
                    continue;
                }

                for alias in &import_from.names {
                    let alias_name = alias.name.as_str();
                    if alias_name == "*" {
                        let lineno = locator.line_number(alias.range().start());
                        modules.push(PyModule {
                            name: from_prefix.clone(),
                            lineno,
                            filepath: rel_filepath.to_string(),
                            from: from_prefix.clone(),
                            type_checking_only: in_type_checking,
                        });
                        continue;
                    }

                    let full_name = if from_prefix.is_empty() {
                        alias_name.to_string()
                    } else {
                        format!("{from_prefix}.{alias_name}")
                    };

                    let lineno = locator.line_number(alias.range().start());
                    modules.push(PyModule {
                        name: full_name,
                        lineno,
                        filepath: rel_filepath.to_string(),
                        from: from_prefix.clone(),
                        type_checking_only: in_type_checking,
                    });
                }
            }
            Stmt::If(if_stmt) => {
                let is_type_checking = is_type_checking_test(&if_stmt.test);
                if is_main_test(&if_stmt.test) {
                    *has_main = true;
                }
                extract_from_stmts(
                    &if_stmt.body,
                    locator,
                    rel_filepath,
                    in_type_checking || is_type_checking,
                    modules,
                    has_main,
                );
                for clause in &if_stmt.elif_else_clauses {
                    extract_from_stmts(
                        &clause.body,
                        locator,
                        rel_filepath,
                        in_type_checking,
                        modules,
                        has_main,
                    );
                }
            }
            Stmt::Try(try_stmt) => {
                extract_from_stmts(
                    &try_stmt.body,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
                for handler in &try_stmt.handlers {
                    let ast::ExceptHandler::ExceptHandler(h) = handler;
                    extract_from_stmts(
                        &h.body,
                        locator,
                        rel_filepath,
                        in_type_checking,
                        modules,
                        has_main,
                    );
                }
                extract_from_stmts(
                    &try_stmt.orelse,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
                extract_from_stmts(
                    &try_stmt.finalbody,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
            }
            // Recurse into all compound statement bodies to find deferred/inline
            // imports. Python allows imports inside functions, classes, with blocks,
            // for loops, while loops, and async variants.
            Stmt::FunctionDef(func_def) => {
                extract_from_stmts(
                    &func_def.body,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
            }
            Stmt::ClassDef(class_def) => {
                extract_from_stmts(
                    &class_def.body,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
            }
            Stmt::With(with_stmt) => {
                extract_from_stmts(
                    &with_stmt.body,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
            }
            Stmt::For(for_stmt) => {
                extract_from_stmts(
                    &for_stmt.body,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
                extract_from_stmts(
                    &for_stmt.orelse,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
            }
            Stmt::While(while_stmt) => {
                extract_from_stmts(
                    &while_stmt.body,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
                extract_from_stmts(
                    &while_stmt.orelse,
                    locator,
                    rel_filepath,
                    in_type_checking,
                    modules,
                    has_main,
                );
            }
            _ => {}
        }
    }
}

/// `TYPE_CHECKING` or `typing.TYPE_CHECKING`.
fn is_type_checking_test(expr: &Expr) -> bool {
    match expr {
        Expr::Name(name) => name.id.as_str() == "TYPE_CHECKING",
        Expr::Attribute(attr) => {
            attr.attr.as_str() == "TYPE_CHECKING"
                && matches!(&*attr.value, Expr::Name(name) if name.id.as_str() == "typing")
        }
        _ => false,
    }
}

/// `__name__ == "__main__"`.
fn is_main_test(expr: &Expr) -> bool {
    if let Expr::Compare(cmp) = expr {
        if cmp.ops.len() != 1 || cmp.comparators.len() != 1 {
            return false;
        }
        if !matches!(cmp.ops[0], ast::CmpOp::Eq) {
            return false;
        }
        let is_name = matches!(&*cmp.left, Expr::Name(name) if name.id.as_str() == "__name__");
        let is_main =
            matches!(&cmp.comparators[0], Expr::StringLiteral(s) if s.value.to_str() == "__main__");
        return is_name && is_main;
    }
    false
}

fn extract_annotation_comments(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| {
            let trimmed = line.trim();
            if trimmed.starts_with("# gazelle:") {
                Some(trimmed.to_string())
            } else {
                None
            }
        })
        .collect()
}

struct SourceLocator {
    newline_offsets: Vec<usize>,
    len: usize,
}

impl SourceLocator {
    fn new(source: &str) -> Self {
        let newline_offsets = source
            .bytes()
            .enumerate()
            .filter_map(|(i, b)| if b == b'\n' { Some(i) } else { None })
            .collect();
        Self {
            newline_offsets,
            len: source.len(),
        }
    }

    fn line_number(&self, offset: ruff_text_size::TextSize) -> u32 {
        let byte_offset = (offset.to_u32() as usize).min(self.len);
        let line = self
            .newline_offsets
            .partition_point(|newline| *newline < byte_offset);
        (line + 1) as u32
    }
}

fn empty_output(rel_filepath: &str) -> PyFileOutput {
    PyFileOutput {
        file_name: rel_filepath.to_string(),
        modules: Vec::new(),
        comments: Vec::new(),
        has_main: false,
        is_empty: true,
    }
}

#[cfg(test)]
#[path = "py.test.rs"]
mod tests;
