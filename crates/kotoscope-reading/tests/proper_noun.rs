//! `ReadingGenerator::is_known_proper_noun`: lexicon categories separate proper nouns
//! (languages, products, companies) from generic vocabulary.

use kotoscope_reading::ReadingGenerator;

#[test]
fn proper_nouns_from_the_builtin_lexicon() {
    let g = ReadingGenerator::new();
    for w in [
        "Rust",
        "Kubernetes",
        "React",
        "Babel",
        "GraphQL",
        "rust",
        "kubernetes",
    ] {
        assert!(g.is_known_proper_noun(w), "{w}");
    }
    for w in [
        "footer",
        "fallback",
        "rendering",
        "Rendering",
        "adapter",
        "routing",
        "accuracy",
    ] {
        assert!(!g.is_known_proper_noun(w), "{w}");
    }
    assert!(!g.is_known_proper_noun("NotInTheLexiconAtAll"));
}
