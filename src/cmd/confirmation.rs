use crate::diagnostic::{Diagnostic, DiagnosticResult};
use crate::ui;
use crate::write::WriteOp;
use std::io::{self, Write};

pub(crate) fn confirm_destructive_action(
    force: bool,
    op: WriteOp,
    prompt: &str,
    cancellation_message: &str,
) -> DiagnosticResult<bool> {
    if force || op.is_preview() {
        return Ok(true);
    }
    // [[RFC-0002:C-APPLY-COMMAND]]: a batch cannot answer a prompt, so an
    // operation that needs confirmation must say `force = true`.
    if crate::staging::is_active() {
        return Err(Diagnostic::new(
            crate::diagnostic::DiagnosticCode::E1503ApplyConfirmationRequired,
            format!("{prompt} This operation needs confirmation; set force = true in the batch."),
            "apply",
        ));
    }

    print!("{prompt} [y/N] ");
    io::stdout()
        .flush()
        .map_err(|err| Diagnostic::io_error("flush confirmation prompt", err, "stdout"))?;

    let mut response = String::new();
    io::stdin()
        .read_line(&mut response)
        .map_err(|err| Diagnostic::io_error("read confirmation response", err, "stdin"))?;

    if !response.trim().eq_ignore_ascii_case("y") {
        ui::info(cancellation_message);
        return Ok(false);
    }

    Ok(true)
}
