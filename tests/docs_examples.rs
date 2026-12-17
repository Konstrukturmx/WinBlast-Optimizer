//! Examples in the documents must match what the program reads.

use winblast0::core::risk::TweakCatalog;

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
fn the_documented_tweak_format_parses() {
    let md = include_str!("../DEVELOPMENT.md");
    let blocks = toml_blocks(md);
    let tweak_blocks: Vec<_> = blocks.iter().filter(|b| b.contains("[[tweaks]]")).collect();
    assert!(!tweak_blocks.is_empty(), "DEVELOPMENT.md shows a tweak example");
    for block in tweak_blocks {
        let catalog: TweakCatalog =
            toml::from_str(block).unwrap_or_else(|e| panic!("DEVELOPMENT.md tweak example does not parse: {e}\n{block}"));
        assert_eq!(catalog.tweaks.len(), 1);
        assert!(!catalog.tweaks[0].actions.is_empty(), "the example has an action");
    }
}
