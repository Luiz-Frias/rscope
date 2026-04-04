//! Unit tests for the import analysis engine.

use tree_sitter::{Parser, Tree};

use crate::parser::{grammar_for, LangId};

use super::api::{
    find_insertion_point, generate_import_line, is_duplicate, parse_imports,
};
use super::python::classify_group_py;
use super::rust::classify_group_rs;
use super::ts_js::classify_group_ts;
use super::types::{ImportBlock, ImportGroup, ImportKind};

fn parse_ts(source: &str) -> (Tree, ImportBlock) {
    let grammar = grammar_for(LangId::TypeScript);
    let mut parser = Parser::new();
    parser.set_language(&grammar).unwrap();
    let tree = parser.parse(source, None).unwrap();
    let block = parse_imports(source, &tree, LangId::TypeScript);
    (tree, block)
}

fn parse_js(source: &str) -> (Tree, ImportBlock) {
    let grammar = grammar_for(LangId::JavaScript);
    let mut parser = Parser::new();
    parser.set_language(&grammar).unwrap();
    let tree = parser.parse(source, None).unwrap();
    let block = parse_imports(source, &tree, LangId::JavaScript);
    (tree, block)
}

// --- Basic parsing ---

#[test]
fn parse_ts_named_imports() {
    let source = "import { useState, useEffect } from 'react';\n";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 1);
    let imp = &block.imports[0];
    assert_eq!(imp.module_path, "react");
    assert!(imp.names.contains(&"useState".to_string()));
    assert!(imp.names.contains(&"useEffect".to_string()));
    assert_eq!(imp.kind, ImportKind::Value);
    assert_eq!(imp.group, ImportGroup::External);
}

#[test]
fn parse_ts_default_import() {
    let source = "import React from 'react';\n";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 1);
    let imp = &block.imports[0];
    assert_eq!(imp.default_import.as_deref(), Some("React"));
    assert_eq!(imp.kind, ImportKind::Value);
}

#[test]
fn parse_ts_side_effect_import() {
    let source = "import './styles.css';\n";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 1);
    assert_eq!(block.imports[0].kind, ImportKind::SideEffect);
    assert_eq!(block.imports[0].module_path, "./styles.css");
}

#[test]
fn parse_ts_relative_import() {
    let source = "import { helper } from './utils';\n";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 1);
    assert_eq!(block.imports[0].group, ImportGroup::Internal);
}

#[test]
fn parse_ts_multiple_groups() {
    let source = "\
import React from 'react';
import { useState } from 'react';
import { helper } from './utils';
import { Config } from '../config';
";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 4);

    let external: Vec<_> = block
        .imports
        .iter()
        .filter(|i| i.group == ImportGroup::External)
        .collect();
    let relative: Vec<_> = block
        .imports
        .iter()
        .filter(|i| i.group == ImportGroup::Internal)
        .collect();
    assert_eq!(external.len(), 2);
    assert_eq!(relative.len(), 2);
}

#[test]
fn parse_ts_namespace_import() {
    let source = "import * as path from 'path';\n";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 1);
    let imp = &block.imports[0];
    assert_eq!(imp.namespace_import.as_deref(), Some("path"));
    assert_eq!(imp.kind, ImportKind::Value);
}

#[test]
fn parse_js_imports() {
    let source = "import { readFile } from 'fs';\nimport { helper } from './helper';\n";
    let (_, block) = parse_js(source);
    assert_eq!(block.imports.len(), 2);
    assert_eq!(block.imports[0].group, ImportGroup::External);
    assert_eq!(block.imports[1].group, ImportGroup::Internal);
}

// --- Group classification ---

#[test]
fn classify_external() {
    assert_eq!(classify_group_ts("react"), ImportGroup::External);
    assert_eq!(classify_group_ts("@scope/pkg"), ImportGroup::External);
    assert_eq!(classify_group_ts("lodash/map"), ImportGroup::External);
}

#[test]
fn classify_relative() {
    assert_eq!(classify_group_ts("./utils"), ImportGroup::Internal);
    assert_eq!(classify_group_ts("../config"), ImportGroup::Internal);
    assert_eq!(classify_group_ts("./"), ImportGroup::Internal);
}

// --- Dedup ---

#[test]
fn dedup_detects_same_named_import() {
    let source = "import { useState } from 'react';\n";
    let (_, block) = parse_ts(source);
    assert!(is_duplicate(
        &block,
        "react",
        &["useState".to_string()],
        None,
        false
    ));
}

#[test]
fn dedup_misses_different_name() {
    let source = "import { useState } from 'react';\n";
    let (_, block) = parse_ts(source);
    assert!(!is_duplicate(
        &block,
        "react",
        &["useEffect".to_string()],
        None,
        false
    ));
}

#[test]
fn dedup_detects_default_import() {
    let source = "import React from 'react';\n";
    let (_, block) = parse_ts(source);
    assert!(is_duplicate(&block, "react", &[], Some("React"), false));
}

#[test]
fn dedup_side_effect() {
    let source = "import './styles.css';\n";
    let (_, block) = parse_ts(source);
    assert!(is_duplicate(&block, "./styles.css", &[], None, false));
}

#[test]
fn dedup_type_vs_value() {
    let source = "import { FC } from 'react';\n";
    let (_, block) = parse_ts(source);
    // Type import should NOT match a value import of the same name
    assert!(!is_duplicate(
        &block,
        "react",
        &["FC".to_string()],
        None,
        true
    ));
}

// --- Generation ---

#[test]
fn generate_named_import() {
    let line = generate_import_line(
        LangId::TypeScript,
        "react",
        &["useState".to_string(), "useEffect".to_string()],
        None,
        false,
    );
    assert_eq!(line, "import { useEffect, useState } from 'react';");
}

#[test]
fn generate_default_import() {
    let line = generate_import_line(LangId::TypeScript, "react", &[], Some("React"), false);
    assert_eq!(line, "import React from 'react';");
}

#[test]
fn generate_type_import() {
    let line =
        generate_import_line(LangId::TypeScript, "react", &["FC".to_string()], None, true);
    assert_eq!(line, "import type { FC } from 'react';");
}

#[test]
fn generate_side_effect_import() {
    let line = generate_import_line(LangId::TypeScript, "./styles.css", &[], None, false);
    assert_eq!(line, "import './styles.css';");
}

#[test]
fn generate_default_and_named() {
    let line = generate_import_line(
        LangId::TypeScript,
        "react",
        &["useState".to_string()],
        Some("React"),
        false,
    );
    assert_eq!(line, "import React, { useState } from 'react';");
}

#[test]
fn parse_ts_type_import() {
    let source = "import type { FC } from 'react';\n";
    let (_, block) = parse_ts(source);
    assert_eq!(block.imports.len(), 1);
    let imp = &block.imports[0];
    assert_eq!(imp.kind, ImportKind::Type);
    assert!(imp.names.contains(&"FC".to_string()));
    assert_eq!(imp.group, ImportGroup::External);
}

// --- Insertion point ---

#[test]
fn insertion_empty_file() {
    let source = "";
    let (_, block) = parse_ts(source);
    let (offset, _, _) =
        find_insertion_point(source, &block, ImportGroup::External, "react", false);
    assert_eq!(offset, 0);
}

#[test]
fn insertion_alphabetical_within_group() {
    let source = "\
import { a } from 'alpha';
import { c } from 'charlie';
";
    let (_, block) = parse_ts(source);
    let (offset, _, _) =
        find_insertion_point(source, &block, ImportGroup::External, "bravo", false);
    // Should insert before 'charlie' (which starts at line 2)
    let before_charlie = source.find("import { c }").unwrap();
    assert_eq!(offset, before_charlie);
}

// --- Python parsing ---

fn parse_py(source: &str) -> (Tree, ImportBlock) {
    let grammar = grammar_for(LangId::Python);
    let mut parser = Parser::new();
    parser.set_language(&grammar).unwrap();
    let tree = parser.parse(source, None).unwrap();
    let block = parse_imports(source, &tree, LangId::Python);
    (tree, block)
}

#[test]
fn parse_py_import_statement() {
    let source = "import os\nimport sys\n";
    let (_, block) = parse_py(source);
    assert_eq!(block.imports.len(), 2);
    assert_eq!(block.imports[0].module_path, "os");
    assert_eq!(block.imports[1].module_path, "sys");
    assert_eq!(block.imports[0].group, ImportGroup::Stdlib);
}

#[test]
fn parse_py_from_import() {
    let source = "from collections import OrderedDict\nfrom typing import List, Optional\n";
    let (_, block) = parse_py(source);
    assert_eq!(block.imports.len(), 2);
    assert_eq!(block.imports[0].module_path, "collections");
    assert!(block.imports[0].names.contains(&"OrderedDict".to_string()));
    assert_eq!(block.imports[0].group, ImportGroup::Stdlib);
    assert_eq!(block.imports[1].module_path, "typing");
    assert!(block.imports[1].names.contains(&"List".to_string()));
    assert!(block.imports[1].names.contains(&"Optional".to_string()));
}

#[test]
fn parse_py_relative_import() {
    let source = "from . import utils\nfrom ..config import Settings\n";
    let (_, block) = parse_py(source);
    assert_eq!(block.imports.len(), 2);
    assert_eq!(block.imports[0].module_path, ".");
    assert!(block.imports[0].names.contains(&"utils".to_string()));
    assert_eq!(block.imports[0].group, ImportGroup::Internal);
    assert_eq!(block.imports[1].module_path, "..config");
    assert_eq!(block.imports[1].group, ImportGroup::Internal);
}

#[test]
fn classify_py_groups() {
    assert_eq!(classify_group_py("os"), ImportGroup::Stdlib);
    assert_eq!(classify_group_py("sys"), ImportGroup::Stdlib);
    assert_eq!(classify_group_py("json"), ImportGroup::Stdlib);
    assert_eq!(classify_group_py("collections"), ImportGroup::Stdlib);
    assert_eq!(classify_group_py("os.path"), ImportGroup::Stdlib);
    assert_eq!(classify_group_py("requests"), ImportGroup::External);
    assert_eq!(classify_group_py("flask"), ImportGroup::External);
    assert_eq!(classify_group_py("."), ImportGroup::Internal);
    assert_eq!(classify_group_py("..config"), ImportGroup::Internal);
    assert_eq!(classify_group_py(".utils"), ImportGroup::Internal);
}

#[test]
fn parse_py_three_groups() {
    let source = "import os\nimport sys\n\nimport requests\n\nfrom . import utils\n";
    let (_, block) = parse_py(source);
    let stdlib: Vec<_> = block
        .imports
        .iter()
        .filter(|i| i.group == ImportGroup::Stdlib)
        .collect();
    let external: Vec<_> = block
        .imports
        .iter()
        .filter(|i| i.group == ImportGroup::External)
        .collect();
    let internal: Vec<_> = block
        .imports
        .iter()
        .filter(|i| i.group == ImportGroup::Internal)
        .collect();
    assert_eq!(stdlib.len(), 2);
    assert_eq!(external.len(), 1);
    assert_eq!(internal.len(), 1);
}

#[test]
fn generate_py_import() {
    let line = generate_import_line(LangId::Python, "os", &[], None, false);
    assert_eq!(line, "import os");
}

#[test]
fn generate_py_from_import() {
    let line = generate_import_line(
        LangId::Python,
        "collections",
        &["OrderedDict".to_string()],
        None,
        false,
    );
    assert_eq!(line, "from collections import OrderedDict");
}

#[test]
fn generate_py_from_import_multiple() {
    let line = generate_import_line(
        LangId::Python,
        "typing",
        &["Optional".to_string(), "List".to_string()],
        None,
        false,
    );
    assert_eq!(line, "from typing import List, Optional");
}

// --- Rust parsing ---

fn parse_rust(source: &str) -> (Tree, ImportBlock) {
    let grammar = grammar_for(LangId::Rust);
    let mut parser = Parser::new();
    parser.set_language(&grammar).unwrap();
    let tree = parser.parse(source, None).unwrap();
    let block = parse_imports(source, &tree, LangId::Rust);
    (tree, block)
}

#[test]
fn parse_rs_use_std() {
    let source = "use std::collections::HashMap;\nuse std::io::Read;\n";
    let (_, block) = parse_rust(source);
    assert_eq!(block.imports.len(), 2);
    assert_eq!(block.imports[0].module_path, "std::collections::HashMap");
    assert_eq!(block.imports[0].group, ImportGroup::Stdlib);
    assert_eq!(block.imports[1].group, ImportGroup::Stdlib);
}

#[test]
fn parse_rs_use_external() {
    let source = "use serde::{Deserialize, Serialize};\n";
    let (_, block) = parse_rust(source);
    assert_eq!(block.imports.len(), 1);
    assert_eq!(block.imports[0].group, ImportGroup::External);
    assert!(block.imports[0].names.contains(&"Deserialize".to_string()));
    assert!(block.imports[0].names.contains(&"Serialize".to_string()));
}

#[test]
fn parse_rs_use_crate() {
    let source = "use crate::config::Settings;\nuse super::parent::Thing;\n";
    let (_, block) = parse_rust(source);
    assert_eq!(block.imports.len(), 2);
    assert_eq!(block.imports[0].group, ImportGroup::Internal);
    assert_eq!(block.imports[1].group, ImportGroup::Internal);
}

#[test]
fn parse_rs_pub_use() {
    let source = "pub use super::parent::Thing;\n";
    let (_, block) = parse_rust(source);
    assert_eq!(block.imports.len(), 1);
    // `pub` is stored in default_import as a marker
    assert_eq!(block.imports[0].default_import.as_deref(), Some("pub"));
}

#[test]
fn classify_rs_groups() {
    assert_eq!(
        classify_group_rs("std::collections::HashMap"),
        ImportGroup::Stdlib
    );
    assert_eq!(classify_group_rs("core::mem"), ImportGroup::Stdlib);
    assert_eq!(classify_group_rs("alloc::vec"), ImportGroup::Stdlib);
    assert_eq!(
        classify_group_rs("serde::Deserialize"),
        ImportGroup::External
    );
    assert_eq!(classify_group_rs("tokio::runtime"), ImportGroup::External);
    assert_eq!(classify_group_rs("crate::config"), ImportGroup::Internal);
    assert_eq!(classify_group_rs("self::utils"), ImportGroup::Internal);
    assert_eq!(classify_group_rs("super::parent"), ImportGroup::Internal);
}

#[test]
fn generate_rs_use() {
    let line = generate_import_line(LangId::Rust, "std::fmt::Display", &[], None, false);
    assert_eq!(line, "use std::fmt::Display;");
}
