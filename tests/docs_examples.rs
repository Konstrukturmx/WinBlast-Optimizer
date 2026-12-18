//! Examples in the documents must match what the program reads.

use winblast0::core::catalog::parse;

/// The ```toml blocks of a Markdown file.
fn toml_blocks(md: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in md.lines() {
        let t = line.trim_start();
        match &mut current {
            None if t.starts_with("```toml") => current = Some(String::new()),
            Some(_) if t.starts_with("```") => blocks.push(current.take().unwrap()),
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
            None => {}
        }
    }
    blocks
}

#[test]
fn the_documented_catalog_format_parses() {
    let md = include_str!("../DEVELOPMENT.md");
    let blocks = toml_blocks(md);
    let entries: Vec<_> = blocks.iter().filter(|b| b.contains("[[entry]]")).collect();
    assert!(entries.len() >= 2, "DEVELOPMENT.md shows a toggle and a choice example");
    let (mut tweaks, mut settings) = (0, 0);
    for block in entries {
        let c = parse(&[("DEVELOPMENT.md", block)])
            .unwrap_or_else(|e| panic!("DEVELOPMENT.md catalog example does not parse: {e:?}\n{block}"));
        assert!(c.tweaks.iter().all(|t| !t.actions.is_empty()), "the example has an action");
        tweaks += c.tweaks.len();
        settings += c.settings.len();
    }
    assert_eq!((tweaks, settings), (1, 1));
}
