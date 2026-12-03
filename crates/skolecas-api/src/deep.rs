//! Filarbeid kjøres også fra tråder med vanlig stakk (filkommandoene og autolagringen i appen),
//! mens trærne i et dokument kan være dype og behandles rekursivt. Det gjøres derfor på en egen
//! tråd med like stor stakk som motortråden.

const STACK: usize = 64 << 20;

pub(crate) fn run<T: Send, R: Send>(
    value: &mut T,
    job: impl FnOnce(&mut T) -> R + Send,
) -> Result<R, String> {
    std::thread::scope(|scope| {
        let thread = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, move || job(value))
            .map_err(|e| format!("kunne ikke starte en arbeidstråd: {e}"))?;
        Ok(thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)))
    })
}
