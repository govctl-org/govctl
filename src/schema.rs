//! Runtime JSON Schema validation for governance artifacts.

use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use serde_json::Value;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

pub struct SchemaTemplate {
    pub filename: &'static str,
    pub content: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtifactSchema {
    Rfc,
    Clause,
    Adr,
    WorkItem,
    Release,
    Guard,
    Conformance,
}

impl ArtifactSchema {
    pub fn filename(self) -> &'static str {
        match self {
            Self::Rfc => "rfc.schema.json",
            Self::Clause => "clause.schema.json",
            Self::Adr => "adr.schema.json",
            Self::WorkItem => "work.schema.json",
            Self::Release => "release.schema.json",
            Self::Guard => "guard.schema.json",
            Self::Conformance => "conformance.schema.json",
        }
    }

    fn bundled_content(self) -> &'static str {
        match self {
            Self::Rfc => include_str!("../gov/schema/rfc.schema.json"),
            Self::Clause => include_str!("../gov/schema/clause.schema.json"),
            Self::Adr => include_str!("../gov/schema/adr.schema.json"),
            Self::WorkItem => include_str!("../gov/schema/work.schema.json"),
            Self::Release => include_str!("../gov/schema/release.schema.json"),
            Self::Guard => include_str!("../gov/schema/guard.schema.json"),
            Self::Conformance => include_str!("../gov/schema/conformance.schema.json"),
        }
    }

    fn diagnostic_code(self) -> DiagnosticCode {
        match self {
            Self::Rfc => DiagnosticCode::E0101RfcSchemaInvalid,
            Self::Clause => DiagnosticCode::E0201ClauseSchemaInvalid,
            Self::Adr => DiagnosticCode::E0301AdrSchemaInvalid,
            Self::WorkItem => DiagnosticCode::E0401WorkSchemaInvalid,
            Self::Release => DiagnosticCode::E0704ReleaseSchemaInvalid,
            Self::Guard => DiagnosticCode::E1001GuardSchemaInvalid,
            Self::Conformance => DiagnosticCode::E1301ConformanceSchemaInvalid,
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Rfc => "RFC",
            Self::Clause => "clause",
            Self::Adr => "ADR",
            Self::WorkItem => "work item",
            Self::Release => "release",
            Self::Guard => "verification guard",
            Self::Conformance => "conformance case",
        }
    }

    /// Deterministic relative path from an artifact's canonical location to its JSON Schema.
    /// Paths are fixed because the directory layout under `gov/` is not configurable.
    pub fn relative_schema_path(self) -> &'static str {
        match self {
            Self::Rfc => "../../schema/rfc.schema.json",
            Self::Clause => "../../../schema/clause.schema.json",
            Self::Adr => "../schema/adr.schema.json",
            Self::WorkItem => "../schema/work.schema.json",
            Self::Release => "schema/release.schema.json",
            Self::Guard => "../schema/guard.schema.json",
            Self::Conformance => "../schema/conformance.schema.json",
        }
    }
}

/// Prepend a `#:schema` comment header to TOML content for IDE schema association.
pub fn with_schema_header(kind: ArtifactSchema, body: &str) -> String {
    format!("#:schema {}\n\n{}", kind.relative_schema_path(), body)
}

pub const ARTIFACT_SCHEMA_TEMPLATES: &[SchemaTemplate] = &[
    SchemaTemplate {
        filename: "rfc.schema.json",
        content: include_str!("../gov/schema/rfc.schema.json"),
    },
    SchemaTemplate {
        filename: "clause.schema.json",
        content: include_str!("../gov/schema/clause.schema.json"),
    },
    SchemaTemplate {
        filename: "adr.schema.json",
        content: include_str!("../gov/schema/adr.schema.json"),
    },
    SchemaTemplate {
        filename: "work.schema.json",
        content: include_str!("../gov/schema/work.schema.json"),
    },
    SchemaTemplate {
        filename: "release.schema.json",
        content: include_str!("../gov/schema/release.schema.json"),
    },
    SchemaTemplate {
        filename: "guard.schema.json",
        content: include_str!("../gov/schema/guard.schema.json"),
    },
    SchemaTemplate {
        filename: "conformance.schema.json",
        content: include_str!("../gov/schema/conformance.schema.json"),
    },
    SchemaTemplate {
        filename: "apply.schema.json",
        content: include_str!("../gov/schema/apply.schema.json"),
    },
    SchemaTemplate {
        filename: "loop-state.schema.json",
        content: include_str!("../gov/schema/loop-state.schema.json"),
    },
    SchemaTemplate {
        filename: "loop-round.schema.json",
        content: include_str!("../gov/schema/loop-round.schema.json"),
    },
];

// Implements [[RFC-0002:C-GLOBAL-COMMANDS]]: check reports stale bundled schemas
// with W0110 so users can refresh project support files via `govctl migrate`.
pub fn installed_schema_diagnostics(config: &Config) -> Diagnostics {
    let mut diagnostics = Vec::new();
    for template in ARTIFACT_SCHEMA_TEMPLATES {
        let path = config.schema_dir().join(template.filename);
        let display = config.display_string(&path);
        match std::fs::read_to_string(&path) {
            Ok(existing) if normalized_text_eq(&existing, template.content) => {}
            Ok(_) => diagnostics.push(stale_schema_diagnostic(&display)),
            Err(err) if err.kind() == ErrorKind::NotFound => {
                diagnostics.push(stale_schema_diagnostic(&display));
            }
            Err(err) => diagnostics.push(Diagnostic::io_error("read schema file", err, display)),
        }
    }
    diagnostics
}

fn normalized_text_eq(left: &str, right: &str) -> bool {
    left == right || left.replace("\r\n", "\n") == right.replace("\r\n", "\n")
}

fn stale_schema_diagnostic(display_path: &str) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::W0110SchemaOutdated,
        format!(
            "Bundled schema file '{display_path}' is missing or outdated. Run `govctl migrate` to refresh bundled schemas."
        ),
        display_path,
    )
}

pub fn validate_toml_value(
    kind: ArtifactSchema,
    config: &Config,
    artifact_path: &Path,
    value: &toml::Value,
) -> Result<(), Diagnostic> {
    let json_value = serde_json::to_value(value).map_err(|err| {
        Diagnostic::new(
            kind.diagnostic_code(),
            format!(
                "Failed to normalize parsed {} for schema validation: {}",
                kind.display_name(),
                err
            ),
            config.display_string(artifact_path),
        )
    })?;
    validate_value(kind, config, artifact_path, &json_value)
}

fn validate_value(
    kind: ArtifactSchema,
    config: &Config,
    artifact_path: &Path,
    value: &Value,
) -> Result<(), Diagnostic> {
    let artifact_display = config.display_string(artifact_path);
    let schema_path = config.schema_dir().join(kind.filename());
    let schema_display = config.display_string(&schema_path);

    let schema_text = if kind == ArtifactSchema::Conformance
        && config.schema.version < crate::cmd::migrate::CONFORMANCE_SCHEMA_VERSION
    {
        Cow::Borrowed(kind.bundled_content())
    } else {
        match std::fs::read_to_string(&schema_path) {
            Ok(text) => Cow::Owned(text),
            Err(err) if err.kind() == ErrorKind::NotFound => Cow::Borrowed(kind.bundled_content()),
            Err(err) => {
                return Err(Diagnostic::new(
                    kind.diagnostic_code(),
                    format!("Failed to read schema file '{}': {}", schema_display, err),
                    schema_display,
                ));
            }
        }
    };

    let compiled = compiled_validator(kind, &schema_text, &schema_display)?;

    let mut violations: Vec<String> = compiled
        .iter_errors(value)
        .map(|err| err.to_string())
        .collect();
    violations.sort();
    violations.dedup();

    if violations.is_empty() {
        return Ok(());
    }

    let body = violations
        .into_iter()
        .map(|item| format!("  - {item}"))
        .collect::<Vec<_>>()
        .join("\n");

    Err(Diagnostic::new(
        kind.diagnostic_code(),
        format!(
            "{} does not match schema '{}':\n{}",
            kind.display_name(),
            kind.filename(),
            body
        ),
        artifact_display,
    ))
}

/// Disallow external/network `$ref` retrieval when compiling installed JSON Schemas
/// so project and peer validation remain strictly offline ([[RFC-0012:C-DECLARATION]]).
struct OfflineRetriever;

impl jsonschema::Retrieve for OfflineRetriever {
    fn retrieve(
        &self,
        uri: &jsonschema::Uri<String>,
    ) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
        Err(format!("external schema retrieval is disabled: {}", uri.as_str()).into())
    }
}

fn compiled_validator(
    kind: ArtifactSchema,
    schema_text: &str,
    schema_display: &str,
) -> Result<Arc<jsonschema::Validator>, Diagnostic> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<jsonschema::Validator>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Ok(guard) = cache.lock()
        && let Some(validator) = guard.get(schema_text)
    {
        return Ok(Arc::clone(validator));
    }

    let schema_value: Value = serde_json::from_str(schema_text).map_err(|err| {
        Diagnostic::new(
            kind.diagnostic_code(),
            format!("Invalid schema file '{schema_display}': {err}"),
            schema_display.to_string(),
        )
    })?;

    let compiled = Arc::new(
        jsonschema::options()
            .with_retriever(OfflineRetriever)
            .build(&schema_value)
            .map_err(|err| {
                Diagnostic::new(
                    kind.diagnostic_code(),
                    format!("Failed to compile schema '{schema_display}': {err}"),
                    schema_display.to_string(),
                )
            })?,
    );

    if let Ok(mut guard) = cache.lock() {
        guard.insert(schema_text.to_string(), Arc::clone(&compiled));
    }
    Ok(compiled)
}

#[cfg(test)]
mod tests {
    use super::{ArtifactSchema, compiled_validator, normalized_text_eq};
    use std::sync::Arc;

    #[test]
    fn schema_content_comparison_ignores_crlf_conversion() {
        assert!(normalized_text_eq(
            "line one\nline two\n",
            "line one\r\nline two\r\n"
        ));
        assert!(!normalized_text_eq("line one\n", "line two\r\n"));
    }

    #[test]
    fn compiled_validator_rejects_external_http_ref_without_network() {
        let external = r#"{"$ref": "https://example.invalid/schema.json"}"#;
        let err = compiled_validator(ArtifactSchema::Rfc, external, "test.schema.json")
            .err()
            .map(|d| d.message)
            .unwrap_or_default();
        assert!(
            err.contains("external schema retrieval is disabled"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn validator_cache_reuses_compiled_validators_and_reports_invalid_schemas()
    -> Result<(), Box<dyn std::error::Error>> {
        let schema = r#"{"type": "object"}"#;
        let first = compiled_validator(ArtifactSchema::Adr, schema, "test.schema.json")?;
        let second = compiled_validator(ArtifactSchema::Adr, schema, "test.schema.json")?;
        assert!(Arc::ptr_eq(&first, &second));

        assert!(compiled_validator(ArtifactSchema::Adr, "{bad json", "bad.schema.json").is_err());
        assert!(
            compiled_validator(
                ArtifactSchema::Adr,
                r#"{"type": 123}"#,
                "invalid.schema.json"
            )
            .is_err()
        );
        Ok(())
    }
}
