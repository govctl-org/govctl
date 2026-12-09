//! Diagnostic code catalog.

/// Diagnostic severity level
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Error,
    Warning,
    Info,
}

/// Diagnostic error codes.
///
/// Each variant name starts with its code: a level letter (`E`rror,
/// `W`arning, or `I`nfo) and four digits, such as `W0117StaleLocalState`.
/// The code string and the level are derived from that prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
pub enum DiagnosticCode {
    // RFC errors (E01xx)
    E0101RfcSchemaInvalid,
    E0102RfcNotFound,
    E0103RfcIdMismatch,
    E0104RfcInvalidTransition,
    E0105RfcRefNotFound,
    E0106RfcSupersedesNotFound,
    E0107SourceRefUnknown,
    E0108RfcBumpRequiresSummary,
    E0109RfcAlreadyExists,
    E0110RfcInvalidId,
    E0111RfcNoChangelog,
    /// RFC refs or [[...]] targets ADR/WI — violates [[RFC-0000:C-REFERENCE-HIERARCHY]]
    E0112RfcReferenceHierarchy,
    E0113RfcBumpNoAmendment,
    E0114RfcPendingAmendment,
    E0115RfcCurrentChangelogInvalid,

    // Clause errors (E02xx)
    E0201ClauseSchemaInvalid,
    E0202ClauseNotFound,
    E0203ClauseIdMismatch,
    E0204ClausePathInvalid,
    E0206ClauseSupersededByUnknown,
    E0207ClauseSupersededByNotActive,
    E0208ClauseAlreadyDeprecated,
    E0209ClauseAlreadySuperseded,
    E0210ClauseInvalidIdFormat,
    E0211ClauseStillReferenced,
    E0212ClauseSupersessionCycle,
    E0213ClauseSupersededByMissing,
    E0214ClauseAlreadyExists,

    // ADR errors (E03xx)
    E0301AdrSchemaInvalid,
    E0302AdrNotFound,
    E0303AdrInvalidTransition,
    E0304AdrRefNotFound,
    /// Retired; retained to preserve the diagnostic-code registry.
    #[allow(dead_code)]
    E0305AdrCannotDeprecate,
    /// ADR refs or [[...]] targets WI-* — violates [[RFC-0000:C-REFERENCE-HIERARCHY]]
    E0306AdrReferenceHierarchy,
    E0307AdrProjectionConflict,

    // Work Item errors (E04xx)
    E0401WorkSchemaInvalid,
    E0402WorkNotFound,
    E0403WorkInvalidTransition,
    E0404WorkRefNotFound,
    /// Retired; retained to preserve the diagnostic-code registry.
    #[allow(dead_code)]
    E0405WorkDirNotFound,
    /// Retired; retained to preserve the diagnostic-code registry.
    #[allow(dead_code)]
    E0406WorkAmbiguousMatch,
    E0407WorkMissingCriteria,
    E0408WorkCriteriaMissingCategory,
    E0409WorkDependencyInvalid,
    E0410WorkDependencyNotFound,
    E0411WorkDependencyCycle,

    // Config errors (E05xx)
    E0501ConfigInvalid,
    E0502PathNotFound,
    E0503LockTimeout,
    E0504PathConflict,
    E0505MigrationRequired,

    // Signature errors (E06xx)
    E0601SignatureMismatch,
    E0602SignatureMissing,
    E0603RenderedProjectionStale,

    // Release errors (E07xx)
    E0701ReleaseInvalidSemver,
    E0702ReleaseDuplicate,
    E0703ReleaseNoUnreleasedItems,
    E0704ReleaseSchemaInvalid,
    E0705ReleaseRefNotFound,
    E0706ReleaseWorkNotDone,
    E0707ReleaseWorkDuplicate,
    E0708ReleaseHistoryEmpty,
    E0709ReleaseLatestMismatch,

    // Verification Guard errors (E10xx)
    E1001GuardSchemaInvalid,
    E1002GuardNotFound,
    E1003GuardDuplicate,
    E1004GuardCheckFailed,
    E1005GuardTimeout,
    E1006GuardInvalidTitle,
    E1007GuardStillReferenced,
    /// Supplied pass records do not satisfy the guard portion of `done` — [[RFC-0001:C-PASS-RECORD]]
    E1008PassRecordRejected,

    // Tag errors (E11xx)
    /// Tag format is invalid (must match `^[a-z][a-z0-9-]*$`)
    E1101TagInvalidFormat,
    /// Tag already exists in `config.toml` `[tags] allowed`
    E1102TagAlreadyExists,
    /// Tag not found in `config.toml` `[tags] allowed`
    E1103TagNotFound,
    /// Tag is still referenced by one or more artifacts
    E1104TagStillReferenced,
    /// Artifact uses a tag not in `config.toml` `[tags] allowed` — per [[RFC-0002:C-RESOURCES]]
    E1105TagUnknown,
    /// Artifact carries more than one value of a single-value facet — [[RFC-0002:C-FACET-TAGS]]
    E1106TagFacetSingle,
    /// Facet tag used on an artifact kind the facet does not allow — [[RFC-0002:C-FACET-TAGS]]
    E1107TagFacetKind,
    /// Facet declaration in `gov/config.toml` is invalid — [[RFC-0002:C-FACET-TAGS]]
    E1108TagFacetDeclarationInvalid,
    /// An ordinary edit tried to change a tracker-owned facet — [[RFC-0011:C-EXTERNAL-FACETS]]
    E1109TagFacetExternal,

    // Loop state errors (E12xx)
    E1201LoopStateInvalid,
    E1202LoopStateNotFound,
    E1203LoopInvalidTransition,
    E1204LoopInvalidId,
    E1205LoopDependencyNotFound,
    E1206LoopDependencyCycle,
    E1208LoopResumeAmbiguous,
    E1209LoopWorkMismatch,
    E1210LoopExecutionFailed,

    // Conformance Case errors (E13xx)
    E1301ConformanceSchemaInvalid,
    E1302ConformanceNotFound,
    E1303ConformanceDuplicate,
    E1304ConformanceInvalidId,
    E1305ConformanceGraphInvalid,
    E1306ConformanceStillReferenced,

    // Agent integration errors (E14xx)
    E1401AgentIntegrationFailed,

    // Batch and tracker-boundary errors (E15xx)
    /// A `govctl apply` batch file or operation argument is invalid — [[RFC-0002:C-APPLY-COMMAND]]
    E1501ApplyBatchInvalid,
    /// A batch operation or the batch's final validation failed; nothing was written — [[RFC-0002:C-APPLY-COMMAND]]
    E1502ApplyOperationFailed,
    /// A batch operation needs confirmation and does not set `force = true` — [[RFC-0002:C-APPLY-COMMAND]]
    E1503ApplyConfirmationRequired,
    /// A `govctl import` change file is invalid — [[RFC-0011:C-EXTERNAL-APPLY]]
    E1504ImportChangeInvalid,

    // Rename errors (E16xx) — [[RFC-0002:C-CRUD-VERBS]]
    /// No artifact of that kind has the ID to rename
    E1601RenameSourceNotFound,
    /// The new ID is not valid for the kind, or equals the current ID
    E1602RenameIdInvalid,
    /// The new ID names an existing artifact or a live reservation
    E1603RenameIdTaken,
    /// The kind cannot be renamed, or needs an explicit new ID
    E1604RenameNotSupported,
    /// A reference to the old ID lies in text that cannot be edited
    E1605RenameImmutableReference,

    // Cross-project reference errors (E17xx) — [[RFC-0012]]
    /// Cross-project reference names a peer alias not declared under `[projects]`.
    E1701CrossProjectUndeclared,
    /// Cross-project reference target ID does not match a referenceable artifact ID.
    E1702CrossProjectTargetInvalid,
    /// Cross-project reference target does not exist in the resolved peer catalog.
    E1703CrossProjectTargetNotFound,
    /// Declared peer project could not be resolved and `missing = "error"`.
    E1704CrossProjectUnresolved,
    /// Local normative RFC references a peer RFC whose status is `draft`.
    E1705CrossProjectDraftDependency,

    // CLI/Command errors (E08xx)
    E0801MissingRequiredArg,
    E0802ConflictingArgs,
    E0803UnknownField,
    E0804FieldNotEditable,
    E0805EmptyValue,
    E0806InvalidPattern,
    E0807AmbiguousMatch,
    E0808InvalidPrefix,
    E0809ChoreNotAllowed,
    E0810CannotAddToField,
    E0811CannotRemoveFromField,
    E0812FieldEmpty,
    E0813SupersedeNotSupported,
    E0814InvalidPath,
    E0815PathFieldNotFound,
    E0816PathIndexOutOfBounds,
    E0817PathTypeMismatch,
    E0818PathIndexConflict,
    E0819UnknownArtifactType,
    E0820InvalidFieldValue,
    E0821InvalidCommandScope,
    E0822UnsupportedOperation,
    /// Trunk-scoped command invoked outside the primary workspace — [[RFC-0010:C-COMMAND-SCOPE]]
    E0823TrunkScopeViolation,
    /// Version-semantics operation blocked by a live artifact claim held by
    /// another workspace — [[RFC-0010:C-ARTIFACT-CLAIM]].
    E0824ArtifactClaimed,

    // General errors (E09xx)
    E0901IoError,
    /// Retired; retained to preserve the diagnostic-code registry.
    #[allow(dead_code)]
    E0902JsonParseError,
    E0903UnexpectedError,

    // Warnings (W01xx)
    /// Retained for compatibility with diagnostics emitted before current-entry validation.
    #[allow(dead_code)]
    W0101RfcNoChangelog,
    W0102ClauseNoSince,
    W0103AdrNoRefs,
    W0106RenderedReadError,
    W0107SourceRefOutdated,
    W0108WorkPlaceholderDescription,
    /// Retired; retained to preserve the diagnostic-code registry.
    #[allow(dead_code)]
    W0109WorkNoActive,
    W0110SchemaOutdated,
    W0111ProjectSupportOutdated,
    /// Known artifact ID appears in governed prose without [[...]] syntax.
    W0112BareArtifactReference,
    /// ADR context still contains the generated placeholder text.
    W0113AdrPlaceholderContext,
    /// VCS present but primary workspace undeterminable; trunk-scope enforcement inactive.
    W0114TrunkScopeEnforcementInactive,
    /// Coordination registry unavailable or corrupt with VCS present;
    /// degraded to single-checkout behavior — [[RFC-0010:C-REGISTRY]].
    W0115RegistryDegraded,
    /// Content edit on an RFC with a live artifact claim held by another
    /// workspace; never blocks — [[RFC-0010:C-ARTIFACT-CLAIM]].
    W0116ArtifactClaimHeld,
    /// Stale coordination or local state that a person can reclaim.
    W0117StaleLocalState,
    /// Declared peer project could not be resolved and `missing = "warn"`.
    W0118CrossProjectUnresolved,
    /// Local peer `path` and configured `snapshot` disagree on a referenced artifact.
    W0119CrossProjectSnapshotDrift,

    // Informational diagnostics (I04xx)
    /// Retired; retained to preserve the diagnostic-code registry.
    #[allow(dead_code)]
    I0401WorkLegacyInlineHistory,
}

impl DiagnosticCode {
    pub fn level(&self) -> DiagnosticLevel {
        match self.code().as_bytes().first() {
            Some(b'W') => DiagnosticLevel::Warning,
            Some(b'I') => DiagnosticLevel::Info,
            _ => DiagnosticLevel::Error,
        }
    }

    /// The code string, such as `E0101`: the first five characters of the variant name.
    pub fn code(&self) -> &'static str {
        let name: &'static str = self.into();
        name.get(..5).unwrap_or(name)
    }
}

#[cfg(test)]
mod tests {
    use super::{DiagnosticCode, DiagnosticLevel};

    #[test]
    fn code_strings_match_representative_catalog_ids() {
        assert_eq!(DiagnosticCode::E0101RfcSchemaInvalid.code(), "E0101");
        assert_eq!(DiagnosticCode::E0201ClauseSchemaInvalid.code(), "E0201");
        assert_eq!(DiagnosticCode::E0214ClauseAlreadyExists.code(), "E0214");
        assert_eq!(DiagnosticCode::E0301AdrSchemaInvalid.code(), "E0301");
        assert_eq!(DiagnosticCode::E0401WorkSchemaInvalid.code(), "E0401");
        assert_eq!(DiagnosticCode::E0501ConfigInvalid.code(), "E0501");
        assert_eq!(DiagnosticCode::E0701ReleaseInvalidSemver.code(), "E0701");
        assert_eq!(DiagnosticCode::E0709ReleaseLatestMismatch.code(), "E0709");
        assert_eq!(DiagnosticCode::E0801MissingRequiredArg.code(), "E0801");
        assert_eq!(DiagnosticCode::E0901IoError.code(), "E0901");
        assert_eq!(DiagnosticCode::E1001GuardSchemaInvalid.code(), "E1001");
        assert_eq!(DiagnosticCode::E1101TagInvalidFormat.code(), "E1101");
        assert_eq!(DiagnosticCode::E1201LoopStateInvalid.code(), "E1201");
        assert_eq!(DiagnosticCode::E1401AgentIntegrationFailed.code(), "E1401");
        assert_eq!(DiagnosticCode::W0101RfcNoChangelog.code(), "W0101");
        assert_eq!(DiagnosticCode::W0111ProjectSupportOutdated.code(), "W0111");
        assert_eq!(DiagnosticCode::W0112BareArtifactReference.code(), "W0112");
        assert_eq!(DiagnosticCode::W0113AdrPlaceholderContext.code(), "W0113");
        assert_eq!(DiagnosticCode::I0401WorkLegacyInlineHistory.code(), "I0401");
    }

    #[test]
    fn diagnostic_levels_match_error_warning_info_families() {
        assert_eq!(
            DiagnosticCode::E0101RfcSchemaInvalid.level(),
            DiagnosticLevel::Error
        );
        assert_eq!(
            DiagnosticCode::W0101RfcNoChangelog.level(),
            DiagnosticLevel::Warning
        );
        assert_eq!(
            DiagnosticCode::W0110SchemaOutdated.level(),
            DiagnosticLevel::Warning
        );
        assert_eq!(
            DiagnosticCode::W0111ProjectSupportOutdated.level(),
            DiagnosticLevel::Warning
        );
        assert_eq!(
            DiagnosticCode::W0112BareArtifactReference.level(),
            DiagnosticLevel::Warning
        );
        assert_eq!(
            DiagnosticCode::I0401WorkLegacyInlineHistory.level(),
            DiagnosticLevel::Info
        );
    }

    /// The code string and level come from the variant name, so every name
    /// must start with a level letter and four digits, and no code may repeat.
    #[test]
    fn every_variant_name_starts_with_a_unique_code() {
        use strum::IntoEnumIterator;
        let mut seen = std::collections::HashSet::new();
        for variant in DiagnosticCode::iter() {
            let name: &'static str = variant.into();
            let bytes = name.as_bytes();
            assert!(
                bytes.len() > 5
                    && matches!(bytes[0], b'E' | b'W' | b'I')
                    && bytes[1..5].iter().all(u8::is_ascii_digit)
                    && bytes[5].is_ascii_uppercase(),
                "{name} must start with a level letter, four digits, and a capitalized name"
            );
            assert!(
                seen.insert(variant.code()),
                "duplicate code {}",
                variant.code()
            );
        }
    }

    #[test]
    fn retired_codes_keep_their_assignments() {
        assert_eq!(DiagnosticCode::E0305AdrCannotDeprecate.code(), "E0305");
        assert_eq!(DiagnosticCode::E0902JsonParseError.code(), "E0902");
        assert_eq!(DiagnosticCode::W0109WorkNoActive.code(), "W0109");
        assert_eq!(DiagnosticCode::I0401WorkLegacyInlineHistory.code(), "I0401");
    }
}
