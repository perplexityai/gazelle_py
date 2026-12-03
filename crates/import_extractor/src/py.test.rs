use super::*;

#[test]
fn simple_import() {
    let out = extract_imports("import os\nimport sys", "test.py");
    assert_eq!(out.modules.len(), 2);
    assert_eq!(out.modules[0].name, "os");
    assert_eq!(out.modules[1].name, "sys");
    assert_eq!(out.modules[0].from, "");
}

#[test]
fn from_import() {
    let out = extract_imports("from os.path import join, exists", "test.py");
    assert_eq!(out.modules.len(), 2);
    assert_eq!(out.modules[0].name, "os.path.join");
    assert_eq!(out.modules[0].from, "os.path");
    assert_eq!(out.modules[1].name, "os.path.exists");
}

#[test]
fn relative_import() {
    let out = extract_imports("from .sibling import foo", "test.py");
    assert_eq!(out.modules.len(), 1);
    assert_eq!(out.modules[0].name, ".sibling.foo");
    assert_eq!(out.modules[0].from, ".sibling");
}

#[test]
fn bare_relative_import_skipped() {
    let out = extract_imports("from . import foo", "test.py");
    assert_eq!(out.modules.len(), 0);
}

#[test]
fn wildcard_import() {
    let out = extract_imports("from os.path import *", "test.py");
    assert_eq!(out.modules.len(), 1);
    assert_eq!(out.modules[0].name, "os.path");
    assert_eq!(out.modules[0].from, "os.path");
}

#[test]
fn type_checking_block() {
    let out = extract_imports(
        "import os\nif TYPE_CHECKING:\n    import typing\nimport sys",
        "test.py",
    );
    assert_eq!(out.modules.len(), 3);
    assert!(!out.modules[0].type_checking_only);
    assert!(out.modules[1].type_checking_only);
    assert!(!out.modules[2].type_checking_only);
}

#[test]
fn typing_type_checking_block() {
    let out = extract_imports(
        "if typing.TYPE_CHECKING:\n    from foo import Bar",
        "test.py",
    );
    assert_eq!(out.modules.len(), 1);
    assert!(out.modules[0].type_checking_only);
}

#[test]
fn has_main() {
    let out = extract_imports("if __name__ == \"__main__\":\n    main()", "test.py");
    assert!(out.has_main);
}

#[test]
fn no_main() {
    let out = extract_imports("import os", "test.py");
    assert!(!out.has_main);
}

#[test]
fn annotation_comments() {
    let out = extract_imports(
        "# gazelle:ignore sqlalchemy\nimport os\n# regular comment",
        "test.py",
    );
    assert_eq!(out.comments.len(), 1);
    assert_eq!(out.comments[0], "# gazelle:ignore sqlalchemy");
}

#[test]
fn line_numbers() {
    let out = extract_imports("import os\nimport sys\nimport json", "test.py");
    assert_eq!(out.modules[0].lineno, 1);
    assert_eq!(out.modules[1].lineno, 2);
    assert_eq!(out.modules[2].lineno, 3);
}

#[test]
fn try_except_imports() {
    let out = extract_imports(
        "try:\n    import ujson\nexcept ImportError:\n    import json",
        "test.py",
    );
    assert_eq!(out.modules.len(), 2);
    assert_eq!(out.modules[0].name, "ujson");
    assert_eq!(out.modules[1].name, "json");
}

#[test]
fn malformed_file_recovers_valid_imports() {
    let out = extract_imports("import os\ndef {{{broken\nimport sys", "test.py");
    assert!(!out.modules.is_empty());
    assert!(out.modules.iter().any(|m| m.name == "os"));
}

#[test]
fn empty_file() {
    let out = extract_imports("", "test.py");
    assert!(out.modules.is_empty());
    assert!(out.comments.is_empty());
    assert!(!out.has_main);
    assert!(out.is_empty, "blank file should report is_empty=true");
}

#[test]
fn whitespace_only_is_empty() {
    let out = extract_imports("\n\n   \n\t\n", "test.py");
    assert!(out.is_empty);
}

#[test]
fn comments_only_is_empty() {
    // Whole-line `#` comments don't appear in the AST, so a file made up of
    // only blank lines and comments has zero top-level statements.
    let out = extract_imports("# header\n\n# another comment\n", "test.py");
    assert!(out.is_empty);
    assert_eq!(out.comments.len(), 0);
}

#[test]
fn docstring_only_is_empty() {
    let out = extract_imports("\"\"\"module docstring\"\"\"\n", "test.py");
    assert!(out.is_empty);
}

#[test]
fn docstring_plus_code_is_not_empty() {
    let out = extract_imports("\"\"\"module docstring\"\"\"\nimport os\n", "test.py");
    assert!(!out.is_empty);
}

#[test]
fn pass_only_is_not_empty() {
    let out = extract_imports("pass\n", "test.py");
    assert!(!out.is_empty);
}

#[test]
fn import_only_is_not_empty() {
    let out = extract_imports("import os\n", "test.py");
    assert!(!out.is_empty);
}

#[test]
fn trailing_comment_on_code_is_not_empty() {
    // Inline trailing comments are stripped at the AST level but the
    // assignment is still a real statement.
    let out = extract_imports("x = 1  # note\n", "test.py");
    assert!(!out.is_empty);
}

#[test]
fn assignment_only_is_not_empty() {
    // `__all__ = []` is the canonical case where someone explicitly
    // marks a package as code-bearing despite re-exports living elsewhere.
    let out = extract_imports("__all__ = []\n", "test.py");
    assert!(!out.is_empty);
}

#[test]
fn function_body_import() {
    let out = extract_imports(
        "def foo():\n    from bar import baz\n    import qux",
        "test.py",
    );
    assert_eq!(out.modules.len(), 2);
    assert_eq!(out.modules[0].name, "bar.baz");
    assert_eq!(out.modules[1].name, "qux");
}

#[test]
fn extract_from_file_real() {
    let dir = std::env::temp_dir();
    let path = dir.join("test_py_extract_oss.py");
    std::fs::write(&path, "import os\nfrom sys import argv").unwrap();
    let result = extract_imports_from_file(path.to_str().unwrap(), "test.py");
    assert!(result.is_ok());
    let out = result.unwrap();
    assert_eq!(out.modules.len(), 2);
    assert_eq!(out.modules[0].name, "os");
    assert_eq!(out.modules[1].name, "sys.argv");
    std::fs::remove_file(path).ok();
}
