use super::SearchResult;
use crate::config::Config;
use crate::diagnostic::{Diagnostic, DiagnosticCode, DiagnosticResult};
use crate::local_index::{database_path, sqlite_diagnostic};
use crate::model::ArtifactKind;
use rusqlite::{Connection, OptionalExtension, params};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub(super) struct SearchRow {
    pub(super) result: SearchResult,
    pub(super) tags: Vec<String>,
    pub(super) score: f64,
    pub(super) body: String,
}

pub(super) fn query_index(
    config: &Config,
    connection: &Connection,
    terms: &[String],
    kinds: &[ArtifactKind],
    tag_filters: &[String],
    limit: usize,
) -> DiagnosticResult<Vec<SearchResult>> {
    let exact_terms = exact_terms(terms);
    let kind_filter = kinds
        .iter()
        .map(|kind| kind.as_str())
        .collect::<HashSet<_>>();
    let tag_filters = tag_filters.iter().map(String::as_str).collect::<Vec<_>>();

    // [[RFC-0002:C-SEARCH-COMMAND]]: an artifact matches when every term
    // occurs in at least one of its fields. Each term is queried separately,
    // so terms may occur in different fields of the same artifact; the
    // result rows are the union of the per-field matches.
    let mut coverage: HashMap<(String, String), HashSet<usize>> = HashMap::new();
    let mut rows_by_key: HashMap<(String, String, String, Option<i64>), SearchRow> = HashMap::new();
    let mut statement = connection
        .prepare(
            "
            SELECT kind, id, title, path, tags, status, field, element_index,
                   snippet(search_fts, 8, '', '', '...', 18),
                   bm25(search_fts),
                   body
            FROM search_fts
            WHERE search_fts MATCH ?1
            ",
        )
        .map_err(|error| {
            sqlite_diagnostic("prepare search query", error, &database_path(config))
        })?;
    for (term_index, term) in terms.iter().enumerate() {
        let fts_query = fts_query(std::slice::from_ref(term));

        let rows = statement
            .query_map(params![fts_query], |row| {
                let tags_blob: String = row.get(4)?;
                let status: String = row.get(5)?;
                let field: String = row.get(6)?;
                let element_index: Option<i64> = row.get(7)?;
                let snippet: String = row.get(8)?;
                let score: f64 = row.get(9)?;
                let body: String = row.get(10)?;
                Ok((
                    SearchRow {
                        result: SearchResult {
                            kind: row.get(0)?,
                            id: row.get(1)?,
                            title: row.get(2)?,
                            path: row.get(3)?,
                            snippet: clean_snippet(&snippet),
                            field,
                            index: element_index.and_then(|index| usize::try_from(index).ok()),
                            line: None,
                            score: Some(score),
                            status: (!status.is_empty()).then_some(status),
                            scenario_path: None,
                        },
                        tags: decode_tags(&tags_blob),
                        score,
                        body,
                    },
                    element_index,
                ))
            })
            .map_err(|error| {
                Diagnostic::new(
                    DiagnosticCode::E0806InvalidPattern,
                    format!("Invalid search query: {error}"),
                    "search",
                )
            })?;

        for row in rows {
            let (row, element_index) = row.map_err(|error| {
                sqlite_diagnostic("read search result", error, &database_path(config))
            })?;
            if !kind_filter.contains(row.result.kind.as_str())
                || !has_all_tags(&row.tags, &tag_filters)
            {
                continue;
            }
            coverage
                .entry((row.result.kind.clone(), row.result.id.clone()))
                .or_default()
                .insert(term_index);
            let key = (
                row.result.kind.clone(),
                row.result.id.clone(),
                row.result.field.clone(),
                element_index,
            );
            rows_by_key
                .entry(key)
                .and_modify(|known| {
                    // A row matching several terms is the stronger match:
                    // bm25 scores are negative, so summing ranks it better.
                    known.score += row.score;
                    known.result.score = Some(known.score);
                })
                .or_insert(row);
        }
    }

    let mut matches = rows_by_key
        .into_values()
        .filter(|row| {
            coverage
                .get(&(row.result.kind.clone(), row.result.id.clone()))
                .is_some_and(|covered| covered.len() == terms.len())
        })
        .collect::<Vec<_>>();

    matches.sort_by(|left, right| compare_search_rows(left, right, &exact_terms));
    matches.truncate(limit);

    // Lines are computed only for the emitted rows: each field text is
    // probed through a temporary FTS5 table with the index's tokenizer, so
    // stemming, case folding, and diacritics folding agree with the match
    // engine itself. The serialized result never carries the body.
    let probe = LineProbe::open(connection, config)?;
    for row in &mut matches {
        row.result.line = probe.first_match_line(&row.body, terms)?;
    }
    let mut results = matches
        .into_iter()
        .map(|row| row.result)
        .collect::<Vec<_>>();
    populate_scenario_paths(config, &mut results)?;
    Ok(results)
}

/// A temporary FTS5 table with the search index's tokenizer, used to locate
/// the first matching line of a field text with the engine's own matching
/// rules. [[RFC-0002:C-SEARCH-COMMAND]]
struct LineProbe<'a> {
    connection: &'a Connection,
    config: &'a Config,
}

impl LineProbe<'_> {
    fn open<'a>(connection: &'a Connection, config: &'a Config) -> DiagnosticResult<LineProbe<'a>> {
        connection
            .execute_batch(
                "
                CREATE VIRTUAL TABLE IF NOT EXISTS temp.line_probe USING fts5(
                    body,
                    tokenize = 'porter unicode61'
                );
                DELETE FROM line_probe;
                ",
            )
            .map_err(|error| {
                sqlite_diagnostic("initialize line probe", error, &database_path(config))
            })?;
        Ok(LineProbe { connection, config })
    }

    /// The 1-based line of the first match within the field text, or None
    /// when the text is single-line or no line matches on its own (a phrase
    /// spanning a line break). [[RFC-0002:C-SEARCH-COMMAND]]
    fn first_match_line(&self, body: &str, terms: &[String]) -> DiagnosticResult<Option<usize>> {
        if !body.contains('\n') {
            return Ok(None);
        }
        let any_term = terms
            .iter()
            .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" OR ");
        self.probe_first_line(body, &any_term).map_err(|error| {
            sqlite_diagnostic("probe match line", error, &database_path(self.config))
        })
    }

    fn probe_first_line(&self, body: &str, fts_query: &str) -> rusqlite::Result<Option<usize>> {
        self.connection.execute_batch("SAVEPOINT line_probe")?;
        let populate = (|| -> rusqlite::Result<()> {
            self.connection
                .prepare_cached("DELETE FROM line_probe")?
                .execute([])?;
            let mut insert = self
                .connection
                .prepare_cached("INSERT INTO line_probe(rowid, body) VALUES (?1, ?2)")?;
            for (index, line) in body.lines().enumerate() {
                insert.execute(params![index as i64 + 1, line])?;
            }
            Ok(())
        })();
        if let Err(err) = populate {
            let _ = self
                .connection
                .execute_batch("ROLLBACK TO SAVEPOINT line_probe; RELEASE SAVEPOINT line_probe");
            return Err(err);
        }
        self.connection
            .execute_batch("RELEASE SAVEPOINT line_probe")?;
        let line = self
            .connection
            .prepare_cached(
                "SELECT rowid FROM line_probe WHERE line_probe MATCH ?1 ORDER BY rowid LIMIT 1",
            )?
            .query_row(params![fts_query], |row| row.get::<_, i64>(0))
            .optional()?;
        Ok(line.and_then(|rowid| usize::try_from(rowid).ok()))
    }
}

fn populate_scenario_paths(config: &Config, results: &mut [SearchResult]) -> DiagnosticResult<()> {
    if !results.iter().any(|result| result.kind == "conformance") {
        return Ok(());
    }
    let scenario_paths = crate::parse::load_conformance_cases(config)?
        .into_iter()
        .map(|entry| (entry.meta().id.clone(), entry.spec.case.path))
        .collect::<HashMap<_, _>>();
    for result in results {
        if result.kind == "conformance" {
            result.scenario_path = scenario_paths.get(&result.id).cloned();
        }
    }
    Ok(())
}

pub(super) fn compare_search_rows(
    left: &SearchRow,
    right: &SearchRow,
    exact_terms: &HashSet<String>,
) -> Ordering {
    let left_exact = exact_terms.contains(&left.result.id.to_lowercase());
    let right_exact = exact_terms.contains(&right.result.id.to_lowercase());
    match (left_exact, right_exact) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => left
            .score
            .partial_cmp(&right.score)
            .unwrap_or(Ordering::Equal)
            .then_with(|| left.result.kind.cmp(&right.result.kind))
            .then_with(|| left.result.id.cmp(&right.result.id))
            .then_with(|| left.result.field.cmp(&right.result.field))
            .then_with(|| left.result.index.cmp(&right.result.index)),
    }
}

pub(super) fn fts_query(terms: &[String]) -> String {
    terms
        .iter()
        .map(|term| format!("\"{}\"", term.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn exact_terms(terms: &[String]) -> HashSet<String> {
    let mut exact = terms
        .iter()
        .map(|term| term.to_lowercase())
        .collect::<HashSet<_>>();
    exact.insert(terms.join(" ").to_lowercase());
    exact
}

pub(super) fn decode_tags(value: &str) -> Vec<String> {
    value
        .lines()
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_string)
        .collect()
}

/// [[RFC-0002:C-FACET-TAGS]]: values of one facet are alternatives.
pub(super) fn has_all_tags(tags: &[String], filters: &[&str]) -> bool {
    crate::cmd::tag::facets::tags_match(filters, tags)
}

pub(super) fn clean_snippet(snippet: &str) -> String {
    snippet.split_whitespace().collect::<Vec<_>>().join(" ")
}
