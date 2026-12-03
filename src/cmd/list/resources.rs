use super::output::output_list;
use super::summaries::{AdrSummary, ClauseSummary, GuardSummary, RfcSummary, WorkItemSummary};
use crate::ListOutputFormat;
use crate::diagnostic::DiagnosticResult;
use crate::model::{GuardEntry, ProjectIndex, WorkItemStatus};
use serde::Serialize;

pub(super) fn list_rfcs(
    index: &ProjectIndex,
    filter: Option<&str>,
    tags: &[String],
    ctx: &super::ListCtx<'_>,
) -> DiagnosticResult<()> {
    let mut rfcs: Vec<_> = index.rfcs.iter().collect();

    if let Some(f) = filter {
        rfcs.retain(|r| {
            r.rfc.status.as_ref() == f || r.rfc.phase.as_ref() == f || r.rfc.rfc_id.contains(f)
        });
    }

    retain_by_tags(&mut rfcs, tags, |r| r.rfc.tags.as_slice());

    rfcs.sort_by(|a, b| a.rfc.rfc_id.cmp(&b.rfc.rfc_id));

    output_resource_list(
        ctx,
        &mut rfcs,
        &["RFC", "Version", "Status", "Phase", "Title"],
        |rfc| RfcSummary::from_entry(rfc),
        RfcSummary::row,
        |r| r.rfc.tags.as_slice(),
        |_| &[],
    )
}

pub(super) fn list_clauses(
    index: &ProjectIndex,
    filter: Option<&str>,
    tags: &[String],
    ctx: &super::ListCtx<'_>,
) -> DiagnosticResult<()> {
    let mut clauses: Vec<_> = index
        .iter_clauses()
        .map(|(rfc, clause)| (rfc.rfc.rfc_id.clone(), clause))
        .collect();

    if let Some(f) = filter {
        clauses.retain(|(rfc_id, c)| {
            rfc_id == f || c.spec.clause_id.contains(f) || c.spec.status.as_ref() == f
        });
    }

    retain_by_tags(&mut clauses, tags, |(_, c)| c.spec.tags.as_slice());

    clauses.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.spec.clause_id.cmp(&b.1.spec.clause_id))
    });

    output_resource_list(
        ctx,
        &mut clauses,
        &["Clause", "RFC", "Kind", "Status", "Title"],
        |(rfc_id, clause)| ClauseSummary::from_entry(rfc_id, clause),
        ClauseSummary::row,
        |(_, c)| c.spec.tags.as_slice(),
        |_| &[],
    )
}

pub(super) fn list_adrs(
    index: &ProjectIndex,
    filter: Option<&str>,
    tags: &[String],
    ctx: &super::ListCtx<'_>,
) -> DiagnosticResult<()> {
    let mut adrs: Vec<_> = index.adrs.iter().collect();

    if let Some(f) = filter {
        adrs.retain(|a| a.meta().status.as_ref() == f || a.meta().id.contains(f));
    }

    retain_by_tags(&mut adrs, tags, |a| a.meta().tags.as_slice());

    adrs.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));

    output_resource_list(
        ctx,
        &mut adrs,
        &["ADR", "Status", "Date", "Title"],
        |adr| AdrSummary::from_entry(adr),
        AdrSummary::row,
        |a| a.meta().tags.as_slice(),
        |_| &[],
    )
}

pub(super) fn list_guards(
    guards: &[GuardEntry],
    filter: Option<&str>,
    tags: &[String],
    ctx: &super::ListCtx<'_>,
) -> DiagnosticResult<()> {
    let mut items: Vec<_> = guards.iter().collect();

    if let Some(f) = filter {
        items.retain(|g| g.meta().id.contains(f) || g.meta().title.contains(f));
    }

    retain_by_tags(&mut items, tags, |g| g.meta().tags.as_slice());

    items.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));

    output_resource_list(
        ctx,
        &mut items,
        &["Guard", "Title", "Command"],
        |guard| GuardSummary::from_entry(guard),
        GuardSummary::row,
        |g| g.meta().tags.as_slice(),
        |_| &[],
    )
}

pub(super) fn list_work_items(
    index: &ProjectIndex,
    filter: Option<&str>,
    tags: &[String],
    owners: &[String],
    ctx: &super::ListCtx<'_>,
) -> DiagnosticResult<()> {
    let mut items: Vec<_> = index.work_items.iter().collect();

    if let Some(f) = filter {
        match f {
            "all" => {}
            "pending" => {
                items.retain(|i| {
                    i.meta().status == WorkItemStatus::Queue
                        || i.meta().status == WorkItemStatus::Active
                });
            }
            "queue" => items.retain(|i| i.meta().status == WorkItemStatus::Queue),
            "active" => items.retain(|i| i.meta().status == WorkItemStatus::Active),
            "done" => items.retain(|i| i.meta().status == WorkItemStatus::Done),
            "cancelled" => items.retain(|i| i.meta().status == WorkItemStatus::Cancelled),
            other => {
                items.retain(|i| i.meta().status.as_ref() == other || i.meta().id.contains(other));
            }
        }
    }

    retain_by_tags(&mut items, tags, |i| i.meta().tags.as_slice());
    // [[RFC-0002:C-WORK-OWNERS]]: every requested owner must be present.
    retain_by_owners(&mut items, owners, |i| i.meta().owners.as_slice());

    items.sort_by(|a, b| a.meta().id.cmp(&b.meta().id));

    output_resource_list(
        ctx,
        &mut items,
        &["ID", "Status", "Title"],
        |item| WorkItemSummary::from_entry(item),
        WorkItemSummary::row,
        |i| i.meta().tags.as_slice(),
        |i| i.meta().owners.as_slice(),
    )
}

fn output_resource_list<T, S>(
    ctx: &super::ListCtx<'_>,
    items: &mut Vec<T>,
    headers: &[&str],
    to_summary: impl Fn(&T) -> S,
    to_row: impl Fn(&S) -> Vec<String>,
    tags_of: impl Fn(&T) -> &[String],
    owners_of: impl Fn(&T) -> &[String],
) -> DiagnosticResult<()>
where
    S: Serialize,
{
    // [[RFC-0002:C-LIST-GROUPING]]
    if let Some(facet) = &ctx.order.sort_by {
        super::grouping::sort_by_facet(ctx.config, facet, items, &tags_of);
    }
    let (limit, output) = (ctx.limit, ctx.output);
    apply_limit(items, limit);
    let Some(key) = &ctx.order.group_by else {
        let summaries = items.iter().map(to_summary).collect::<Vec<_>>();
        return output_list(&summaries, headers, output, to_row);
    };
    let groups = super::grouping::group(ctx.config, key, items, &tags_of, &owners_of);
    match output {
        ListOutputFormat::Json | ListOutputFormat::Yaml => {
            #[derive(Serialize)]
            struct Group<S> {
                group: Option<String>,
                items: Vec<S>,
            }
            let document: Vec<Group<S>> = groups
                .into_iter()
                .map(|(group, members)| Group {
                    group,
                    items: members.into_iter().map(&to_summary).collect(),
                })
                .collect();
            output_list(&document, headers, output, |_| Vec::new())
        }
        ListOutputFormat::Table => {
            for (index, (group, members)) in groups.into_iter().enumerate() {
                if index > 0 {
                    println!();
                }
                println!("{}", group.as_deref().unwrap_or("(none)"));
                let summaries = members.into_iter().map(&to_summary).collect::<Vec<_>>();
                output_list(&summaries, headers, output, &to_row)?;
            }
            Ok(())
        }
    }
}

fn apply_limit<T>(items: &mut Vec<T>, limit: Option<usize>) {
    if let Some(n) = limit {
        items.truncate(n);
    }
}

fn retain_by_owners<T, F>(items: &mut Vec<T>, required: &[String], mut owners_for: F)
where
    F: for<'a> FnMut(&'a T) -> &'a [String],
{
    if required.is_empty() {
        return;
    }
    items.retain(|item| {
        let stored = owners_for(item);
        required
            .iter()
            .all(|owner| stored.iter().any(|candidate| candidate == owner))
    });
}

fn retain_by_tags<T, F>(items: &mut Vec<T>, required: &[String], mut tags_for: F)
where
    F: for<'a> FnMut(&'a T) -> &'a [String],
{
    if required.is_empty() {
        return;
    }
    items.retain(|item| crate::cmd::tag::facets::tags_match(required, tags_for(item)));
}
