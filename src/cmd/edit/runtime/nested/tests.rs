use super::*;
use serde_json::json;

fn path(input: &str) -> Result<FieldPath, Box<dyn std::error::Error>> {
    Ok(crate::cmd::edit::path::parse_field_path(input)?)
}

#[test]
fn test_add_nested_object_list_value_deduplicates_by_text() -> Result<(), Box<dyn std::error::Error>>
{
    let mut doc = json!({
        "content": {
            "alternatives": [
                { "text": "Option A", "status": "considered", "pros": [], "cons": [] }
            ]
        }
    });

    add_nested_list_value(
        ArtifactKind::Adr,
        &mut doc,
        &path("alternatives")?,
        "Option A",
        "ADR-0001",
    )?;
    add_nested_list_value(
        ArtifactKind::Adr,
        &mut doc,
        &path("alternatives")?,
        "Option B",
        "ADR-0001",
    )?;

    let alternatives = doc["content"]["alternatives"]
        .as_array()
        .ok_or("expected array")?;
    assert_eq!(alternatives.len(), 2);
    assert_eq!(alternatives[1]["text"], "Option B");
    Ok(())
}

#[test]
fn test_set_nested_field_rejects_list_path_without_index() -> Result<(), Box<dyn std::error::Error>>
{
    let mut doc = json!({
        "content": {
            "alternatives": [
                { "text": "Option A", "status": "considered", "pros": [], "cons": [] }
            ]
        }
    });

    let result = set_nested_field(
        ArtifactKind::Adr,
        &mut doc,
        &path("alternatives[0].pros")?,
        "oops",
        "ADR-0001",
    );
    assert!(result.is_err());
    let err = result.err().ok_or("expected Err")?;
    assert_eq!(err.code, DiagnosticCode::E0817PathTypeMismatch);
    Ok(())
}
