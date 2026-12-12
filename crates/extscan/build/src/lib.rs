use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

use heck::ToUpperCamelCase;
use tree_sitter_generate::{PARSER_HEADER, generate_parser_for_grammar, load_grammar_file};

pub fn build() -> Result<(), Box<dyn Error>> {
    println!("cargo::rerun-if-changed=grammar.js");
    let out = PathBuf::from(std::env::var("OUT_DIR")?);
    let grammar = load_grammar_file(Path::new("grammar.js"), None)?;
    let mut diagnostics = Vec::new();
    let (name, parser) = generate_parser_for_grammar(
        &grammar,
        Some((0, 0, 0)),
        Default::default(),
        &mut diagnostics,
    )?;
    for diagnostic in diagnostics {
        for line in diagnostic.to_string().lines() {
            println!("cargo::warning={line}");
        }
    }

    fs::write(out.join("tokens.rs"), tokens(&parser)?)?;
    fs::write(out.join("grammar.json"), grammar)?;
    fs::create_dir_all(out.join("tree_sitter"))?;
    fs::write(out.join("tree_sitter/parser.h"), PARSER_HEADER)?;
    let source = out.join("parser.c");
    fs::write(&source, parser)?;
    cc::Build::new()
        .std("c11")
        .include(&out)
        .file(source)
        .try_compile(&format!("tree-sitter-{name}"))?;
    println!("cargo::rustc-env=PLOTNIK_LANGUAGE=tree_sitter_{name}");
    Ok(())
}

fn tokens(parser: &str) -> Result<String, Box<dyn Error>> {
    let count: usize = parser
        .lines()
        .find_map(|line| line.strip_prefix("#define EXTERNAL_TOKEN_COUNT "))
        .ok_or("missing external token count")?
        .parse()?;
    let (_, body) = parser
        .split_once("enum ts_external_scanner_symbol_identifiers {")
        .ok_or("grammar needs external tokens")?;
    let (body, _) = body
        .split_once("};")
        .ok_or("unterminated external token enum")?;

    let mut names = Vec::with_capacity(count);
    for (index, entry) in body.trim().split_terminator(',').enumerate() {
        let (name, value) = entry
            .trim()
            .strip_prefix("ts_external_token_")
            .and_then(|entry| entry.split_once(" = "))
            .ok_or("malformed external token")?;
        if value.parse::<usize>()? != index {
            return Err(format!("unexpected external token index for {name}").into());
        }
        let variant = variant_name(name);
        if names.contains(&variant) {
            return Err(format!("duplicate Rust token name {variant} for {name}").into());
        }
        names.push(variant);
    }
    if names.len() != count {
        return Err("external token count differs from the generated enum".into());
    }
    let variants = names.join(", ");
    Ok(format!(
        "plotnik_extscan::state! {{
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            #[repr(u16)]
            pub enum Token {{ {variants} }}
        }}
        pub const NAMES: [&str; {count}] = {names:?};"
    ))
}

fn variant_name(name: &str) -> String {
    let variant = name.to_upper_camel_case();
    if variant.is_empty() {
        return "Underscore".repeat(name.len().max(1));
    }
    if variant == "Self" || variant.as_bytes()[0].is_ascii_digit() {
        return format!("Token{variant}");
    }
    variant
}
