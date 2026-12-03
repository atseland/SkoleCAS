//! Filarbeid kjøres også fra tråder med vanlig stakk (filkommandoene og autolagringen i appen),
//! mens trærne i et dokument kan være dype og behandles rekursivt. Det gjøres derfor på en egen
//! tråd med like stor stakk som motortråden.

use skolecas_expr::Message;
use skolecas_expr::msg;
const STACK: usize = 64 << 20;

pub(crate) fn run<T: Send, R: Send>(
    value: &mut T,
    job: impl FnOnce(&mut T) -> R + Send,
) -> Result<R, Message> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, move || job(value))
            .map_err(|e| msg!("rpc.thread", reason = e.to_string()))?;
        Ok(thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })
}
