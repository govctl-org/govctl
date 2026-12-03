use super::ValidationResult;
use crate::config::Config;
use crate::model::ProjectIndex;

/// Validate that all artifact tags are in the allowed set and well-formed.
///
/// Per [[RFC-0002:C-RESOURCES]] controlled-vocabulary tags: every tag used by an
/// artifact must be listed in `config.toml` `[tags] allowed`, and each tag must match
/// the format `^[a-z][a-z0-9-]*$`.
pub(super) fn validate_artifact_tags(
    index: &ProjectIndex,
    config: &Config,
    result: &mut ValidationResult,
) {
    // [[RFC-0002:C-FACET-TAGS]]: facet declarations are part of tag validation.
    result
        .diagnostics
        .extend(crate::cmd::tag::facets::validate_declarations(config));
    let mut check_tags = |tags: &[String], artifact_id: &str, path_display: &str| {
        for tag in tags {
            if let Err(diagnostic) =
                crate::cmd::tag::validate_artifact_tag(config, artifact_id, tag, path_display)
            {
                result.diagnostics.push(diagnostic);
            }
        }
        for (facet, values) in crate::cmd::tag::facets::single_facet_conflicts(config, tags) {
            result.diagnostics.push(crate::diagnostic::Diagnostic::new(
                crate::diagnostic::DiagnosticCode::E1106TagFacetSingle,
                format!(
                    "Artifact '{artifact_id}' has more than one value of single-value facet '{facet}': {}",
                    values.join(", ")
                ),
                path_display,
            ));
        }
    };

    for rfc in &index.rfcs {
        let path = config.display_string(&rfc.path);
        check_tags(&rfc.rfc.tags, &rfc.rfc.rfc_id, &path);
    }

    for (rfc, clause) in index.iter_clauses() {
        let clause_id = format!("{}:{}", rfc.rfc.rfc_id, clause.spec.clause_id);
        let path = config.display_string(&clause.path);
        check_tags(&clause.spec.tags, &clause_id, &path);
    }

    for adr in &index.adrs {
        let path = config.display_string(&adr.path);
        check_tags(&adr.spec.govctl.tags, &adr.meta().id, &path);
    }

    for work in &index.work_items {
        let path = config.display_string(&work.path);
        check_tags(&work.spec.govctl.tags, &work.meta().id, &path);
    }

    for case in &index.conformance_cases {
        let path = config.display_string(&case.path);
        check_tags(&case.meta().tags, &case.meta().id, &path);
    }

    if let Ok(guard_result) = crate::parse::load_guards_with_warnings(config) {
        for guard in &guard_result.items {
            let path = config.display_string(&guard.path);
            check_tags(&guard.spec.govctl.tags, &guard.meta().id, &path);
        }
    }
}
