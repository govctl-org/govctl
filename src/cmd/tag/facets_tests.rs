use super::*;

fn tags(list: &[&str]) -> Vec<String> {
    list.iter().map(|tag| tag.to_string()).collect()
}

#[test]
fn parse_distinguishes_plain_and_facet_tags() {
    assert_eq!(parse("cli"), TagRef::Plain("cli"));
    assert_eq!(
        parse("priority:p1"),
        TagRef::Facet {
            facet: "priority",
            value: "p1"
        }
    );
}

#[test]
fn filter_values_of_one_facet_are_alternatives() {
    let artifact = tags(&["cli", "priority:p1", "area:storage"]);
    assert!(tags_match(&["priority:p0", "priority:p1"], &artifact));
    assert!(tags_match(
        &["cli", "priority:p0", "priority:p1"],
        &artifact
    ));
    assert!(!tags_match(&["priority:p0", "priority:p2"], &artifact));
    assert!(!tags_match(&["priority:p1", "area:network"], &artifact));
    assert!(!tags_match(&["cli", "validation"], &artifact));
    assert!(tags_match::<&str>(&[], &artifact));
}

#[test]
fn tag_names_follow_the_grammar() {
    assert!(is_tag_name("p0"));
    assert!(is_tag_name("area-x"));
    assert!(!is_tag_name("P0"));
    assert!(!is_tag_name("0p"));
    assert!(!is_tag_name(""));
}
