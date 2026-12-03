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

/// A facet name, its values, `single`, and `kinds`.
type FacetSpec<'a> = (&'a str, &'a [&'a str], bool, Option<&'a [&'a str]>);

fn config_with(facets: &[FacetSpec<'_>]) -> Config {
    let mut config = Config::default();
    config.schema.version = crate::cmd::migrate::FACET_TAG_SCHEMA_VERSION;
    for (name, values, single, kinds) in facets {
        config.tags.facets.insert(
            name.to_string(),
            crate::config::FacetConfig {
                values: values.iter().map(|value| value.to_string()).collect(),
                single: *single,
                kinds: kinds.map(|kinds| kinds.iter().map(|kind| kind.to_string()).collect()),
                managed_by: None,
            },
        );
    }
    config
}

#[test]
fn facet_tags_are_validated_against_declarations() {
    let config = config_with(&[("priority", &["p0", "p1"], true, Some(&["work"]))]);
    let ok = validate_facet_tag(
        &config,
        "priority",
        "p0",
        Some(ArtifactKind::Work),
        "T",
        "f",
    );
    assert!(ok.is_ok());
    let cases = [
        (
            "area",
            "x",
            Some(ArtifactKind::Work),
            DiagnosticCode::E1105TagUnknown,
        ),
        (
            "priority",
            "p9",
            Some(ArtifactKind::Work),
            DiagnosticCode::E1105TagUnknown,
        ),
        (
            "priority",
            "p0",
            Some(ArtifactKind::Adr),
            DiagnosticCode::E1107TagFacetKind,
        ),
        (
            "Priority",
            "p0",
            None,
            DiagnosticCode::E1101TagInvalidFormat,
        ),
    ];
    for (facet, value, kind, code) in cases {
        let err = validate_facet_tag(&config, facet, value, kind, "T", "f").err();
        assert_eq!(err.map(|err| err.code), Some(code), "{facet}:{value}");
    }
    let mut old = config.clone();
    old.schema.version = crate::cmd::migrate::REQUIRED_SCHEMA_VERSION;
    let err = validate_facet_tag(&old, "priority", "p0", None, "T", "f").err();
    assert_eq!(
        err.map(|err| err.code),
        Some(DiagnosticCode::E0505MigrationRequired)
    );
}

#[test]
fn declarations_and_single_values_are_checked() {
    let mut config = config_with(&[
        ("priority", &["p0", "p1"], true, None),
        ("Bad", &[], false, None),
        ("area", &["x", "x", "Y"], false, Some(&["nope"])),
    ]);
    config.tags.allowed = vec!["area".to_string()];
    let codes: Vec<_> = validate_declarations(&config)
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(codes.len(), 6, "{codes:?}");
    assert!(
        codes
            .iter()
            .all(|code| *code == DiagnosticCode::E1108TagFacetDeclarationInvalid)
    );

    let conflicts = single_facet_conflicts(
        &config,
        &tags(&["priority:p0", "priority:p1", "area:x", "area:y"]),
    );
    assert_eq!(
        conflicts,
        vec![("priority".to_string(), vec!["p0".into(), "p1".into()])]
    );
    assert_eq!(
        value_rank(&config, "priority", &tags(&["priority:p1"])),
        Some((1, "p1".into()))
    );
    assert_eq!(value_rank(&config, "priority", &tags(&["cli"])), None);

    let mut old = config.clone();
    old.schema.version = crate::cmd::migrate::REQUIRED_SCHEMA_VERSION;
    let codes: Vec<_> = validate_declarations(&old)
        .into_iter()
        .map(|d| d.code)
        .collect();
    assert_eq!(codes, vec![DiagnosticCode::E0505MigrationRequired]);
}

#[test]
fn grouping_orders_groups_and_puts_the_rest_last() {
    use crate::cmd::list::grouping::{ListOrder, group, sort_by_facet, validate};
    let config = config_with(&[("priority", &["p0", "p1", "p2"], true, Some(&["work"]))]);
    let items = vec![
        (tags(&["priority:p2"]), tags(&["bob"])),
        (tags(&[]), tags(&[])),
        (tags(&["priority:p0"]), tags(&["alice", "bob"])),
    ];
    let mut sorted = items.clone();
    sort_by_facet(&config, "priority", &mut sorted, |item| item.0.as_slice());
    assert_eq!(sorted[0].0, tags(&["priority:p0"]));
    assert!(sorted[2].0.is_empty());

    let groups = group(
        &config,
        "priority",
        &items,
        |item| item.0.as_slice(),
        |item| item.1.as_slice(),
    );
    let names: Vec<_> = groups
        .iter()
        .map(|(name, members)| (name.clone(), members.len()))
        .collect();
    assert_eq!(
        names,
        vec![(Some("p0".into()), 1), (Some("p2".into()), 1), (None, 1)]
    );
    let owners = group(
        &config,
        "owner",
        &items,
        |item| item.0.as_slice(),
        |item| item.1.as_slice(),
    );
    let names: Vec<_> = owners
        .iter()
        .map(|(name, members)| (name.clone(), members.len()))
        .collect();
    assert_eq!(
        names,
        vec![
            (Some("alice".into()), 1),
            (Some("bob".into()), 2),
            (None, 1)
        ]
    );

    let order = |sort: Option<&str>, group: Option<&str>| ListOrder {
        sort_by: sort.map(str::to_string),
        group_by: group.map(str::to_string),
    };
    assert!(
        validate(
            &config,
            ArtifactKind::Work,
            &order(Some("priority"), Some("owner"))
        )
        .is_ok()
    );
    assert!(validate(&config, ArtifactKind::Adr, &order(Some("priority"), None)).is_err());
    assert!(validate(&config, ArtifactKind::Adr, &order(None, Some("owner"))).is_err());
    assert!(validate(&config, ArtifactKind::Work, &order(None, Some("area"))).is_err());
}
