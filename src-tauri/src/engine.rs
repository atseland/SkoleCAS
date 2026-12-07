//! Motortråden: kommandoer og skallets egne oppgaver kjøres én og én, i køens rekkefølge, på en
//! tråd med stor stakk. En panic gir feil til alle som venter på kommandoen, og tråden går videre.
//! Hovedtråden legger bare ting i køen og venter aldri på motoren.
//!
//! Løkken kjenner verken appen eller vinduet, så den prøves for seg.

use std::collections::VecDeque;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};

use serde_json::Value;
use skolecas_api::rpc;
use skolecas_api::{ErrorDto, Host, Language, msg};

use crate::coalesce::{self, Job};

/// Stakken til tråder som regner ut dokumentet; dype uttrykk trenger den.
const STACK: usize = 64 * 1024 * 1024;

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EngineReply {
    pub(crate) ok: Option<Value>,
    pub(crate) error: Option<ErrorDto>,
}

/// En som venter på svaret på en kommando.
pub(crate) trait Answer {
    fn answer(&self, reply: EngineReply) -> Result<(), String>;
}

/// Noe i motorens kø.
pub(crate) enum Message<R> {
    Command(Job<R>),
    /// Skallets egne oppgaver, f.eks. hendelser til eksamensloggen.
    Task(Box<dyn FnOnce(&mut Host) + Send>),
}

/// Det skallet speiler fra verten etter hver melding, så det kan leses uten lås.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Observed {
    pub(crate) exam: bool,
    pub(crate) title: String,
    /// Språket brukeren har valgt, til menyen og filvelgerne.
    pub(crate) language: Language,
}

/// Vent til alt som står i køen nå, er utført.
pub(crate) fn drain<R>(jobs: &Sender<Message<R>>) {
    let (done, reached) = mpsc::channel::<()>();
    let task = Message::Task(Box::new(move |_| {
        // Ingen lytter hvis den som ventet, er borte.
        let _ = done.send(());
    }));
    // Er motoren borte, er det heller ingenting å vente på.
    if jobs.send(task).is_ok() {
        let _ = reached.recv();
    }
}

/// Kjør `work` på en egen tråd med motorens stakk og vent på den.
pub(crate) fn on_big_stack<T: Send>(
    work: impl FnOnce() -> Result<T, ErrorDto> + Send,
) -> Result<T, ErrorDto> {
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("skolecas-fil".to_owned())
            .stack_size(STACK)
            .spawn_scoped(scope, work)
            .map_err(|e| ErrorDto::from(msg!("rpc.thread", reason = e.to_string())))?
            .join()
            .unwrap_or_else(|_| Err(rpc::engine_panic().into()))
    })
}

/// Start motortråden.
pub(crate) fn spawn(work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("skolecas-motor".to_owned())
        .stack_size(STACK)
        .spawn(work)
        .map(drop)
}

/// Motorløkken. Går til alle avsendere er borte. `execute` utfører en kommando, og `after` får se
/// verten etter hver melding, før svaret sendes.
pub(crate) fn run<R: Answer>(
    inbox: &Receiver<Message<R>>,
    host: &Mutex<Host>,
    mut execute: impl FnMut(&mut Host, &str, Value) -> Result<Value, ErrorDto>,
    mut after: impl FnMut(Observed),
) {
    let mut observe = || {
        let seen = rpc::guarded(host, |h| {
            let language = h.app_settings().language.unwrap_or_default();
            Ok::<_, ErrorDto>(Observed { exam: h.exam_active(), title: h.title(), language })
        });
        if let Ok(seen) = seen {
            // En feil i vindushåndteringen skal heller ikke stoppe motoren.
            let _ = panic::catch_unwind(AssertUnwindSafe(|| after(seen)));
        }
    };
    let mut queue = VecDeque::new();
    loop {
        if queue.is_empty() {
            let Ok(message) = inbox.recv() else { break };
            queue.push_back(message);
        }
        queue.extend(inbox.try_iter());
        let job = match queue.pop_front() {
            None => continue,
            Some(Message::Task(task)) => {
                if let Err(e) = rpc::guarded(host, |h| {
                    task(h);
                    Ok::<_, ErrorDto>(())
                }) {
                    eprintln!("En oppgave i motorkøen feilet: {e}");
                }
                observe();
                continue;
            }
            Some(Message::Command(first)) => {
                // Bare kommandoene fram til neste oppgave kan slås sammen.
                let mut commands = VecDeque::from([first]);
                while matches!(queue.front(), Some(Message::Command(_))) {
                    if let Some(Message::Command(job)) = queue.pop_front() {
                        commands.push_back(job);
                    }
                }
                let job = coalesce::next(&mut commands);
                for rest in commands.into_iter().rev() {
                    queue.push_front(Message::Command(rest));
                }
                let Some(job) = job else { continue };
                job
            }
        };
        let Job { command, args, mut replies } = job;
        let result = rpc::guarded(host, |h| execute(h, &command, args));
        observe();
        // Kommandoer skallet selv har lagt i køen, venter ingen på.
        if replies.is_empty()
            && let Err(e) = &result
        {
            eprintln!("«{command}» feilet: {e}");
        }
        let reply = match result {
            Ok(v) => EngineReply { ok: Some(v), error: None },
            Err(e) => EngineReply { ok: None, error: Some(e) },
        };
        // Svaret kan være stort; det kopieres bare når flere venter på det.
        let last = replies.pop();
        let failed = |e| eprintln!("Kunne ikke sende svar på «{command}»: {e}");
        for waiting in replies {
            waiting.answer(reply.clone()).unwrap_or_else(failed);
        }
        if let Some(waiting) = last {
            waiting.answer(reply).unwrap_or_else(failed);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;
    use skolecas_api::ExamEventKind;

    use skolecas_api::rpc::ENGINE_PANIC;

    use super::*;

    /// Svarene samles med nummeret på den som ventet.
    struct Waiting(u32, Sender<(u32, Option<Value>, Option<ErrorDto>)>);

    impl Answer for Waiting {
        fn answer(&self, reply: EngineReply) -> Result<(), String> {
            self.1.send((self.0, reply.ok, reply.error)).map_err(|e| e.to_string())
        }
    }

    fn execute(host: &mut Host, command: &str, args: Value) -> Result<Value, ErrorDto> {
        match command {
            "boom" | "set_slider" if args["boom"] == true => panic!("testpanikk"),
            c => rpc::call(host, c, args),
        }
    }

    #[test]
    fn a_panic_answers_everyone_who_waited_and_the_engine_goes_on() {
        let (jobs, inbox) = mpsc::channel();
        let (answers, answered) = mpsc::channel();
        let job = |command: &str, args: Value, who: u32| {
            let replies = vec![Waiting(who, answers.clone())];
            Message::Command(Job { command: command.to_owned(), args, replies })
        };
        // To bevegelser slås sammen, og den som blir igjen, får panic.
        let slide = |boom| json!({ "id": 1, "value": 1.0, "gesture": 7, "boom": boom });
        jobs.send(job("set_slider", slide(false), 1)).unwrap();
        jobs.send(job("set_slider", slide(true), 2)).unwrap();
        jobs.send(job("eval_input", json!({ "text": "a = 1" }), 3)).unwrap();
        jobs.send(Message::Task(Box::new(|_| panic!("testpanikk i en oppgave")))).unwrap();
        jobs.send(job("objects", json!({}), 4)).unwrap();
        drop(jobs);
        let host = Mutex::new(Host::new(None));
        run(&inbox, &host, execute, |_| {});
        let got: Vec<_> = answered.try_iter().collect();
        let mut failed: Vec<u32> = got
            .iter()
            .filter(|(.., e)| e.as_ref().is_some_and(|e| e.code == ENGINE_PANIC))
            .map(|(who, ..)| *who)
            .collect();
        failed.sort_unstable();
        assert_eq!(failed, [1, 2]);
        let objects = got.iter().find(|(who, ..)| *who == 4).and_then(|(_, ok, _)| ok.clone());
        assert_eq!(objects.unwrap()[0]["name"], "a");
    }

    #[test]
    fn the_shell_sees_the_exam_start_and_tasks_keep_their_place() {
        let (jobs, inbox) = mpsc::channel::<Message<Waiting>>();
        let start = Job {
            command: "exam_start".to_owned(),
            args: json!({ "blockPaste": false }),
            replies: Vec::new(),
        };
        jobs.send(Message::Command(start)).unwrap();
        let at = skolecas_api::exam_clock();
        jobs.send(Message::Task(Box::new(move |h| {
            h.exam_event_at(ExamEventKind::FocusLost, at);
        })))
        .unwrap();
        drop(jobs);
        // Eksamensmodus er bevisst avskrudd (brukerens beslutning 2026-12-07); testen slår den på.
        let host = Mutex::new(Host::with_exam(None, true));
        let mut seen = Vec::new();
        run(&inbox, &host, rpc::call, |o| seen.push(o.exam));
        assert_eq!(seen, [true, true]);
        assert_eq!(rpc::lock(&host).exam_status().counts.focus_losses, 1);
    }

    #[test]
    fn the_shell_sees_the_chosen_language() {
        let (jobs, inbox) = mpsc::channel::<Message<Waiting>>();
        let settings = json!({ "settings": { "language": "en" } });
        for (command, args) in [("objects", json!({})), ("set_app_settings", settings)] {
            let job = Job { command: command.to_owned(), args, replies: Vec::new() };
            jobs.send(Message::Command(job)).unwrap();
            jobs.send(Message::Task(Box::new(|_| {}))).unwrap();
        }
        drop(jobs);
        let host = Mutex::new(Host::new(None));
        let mut seen = Vec::new();
        run(&inbox, &host, rpc::call, |o| seen.push(o.language));
        assert_eq!(seen, [Language::Nb, Language::Nb, Language::En, Language::En]);
    }

    #[test]
    fn draining_waits_for_what_was_queued_first() {
        let host = Arc::new(Mutex::new(Host::new(None)));
        let (jobs, inbox) = mpsc::channel::<Message<Waiting>>();
        let engine_host = Arc::clone(&host);
        let engine = std::thread::spawn(move || run(&inbox, &engine_host, rpc::call, |_| {}));
        let job = Job {
            command: "eval_input".to_owned(),
            args: json!({ "text": "a = 1" }),
            replies: Vec::new(),
        };
        jobs.send(Message::Command(job)).unwrap();
        drain(&jobs);
        assert_eq!(rpc::lock(&host).session.objects().len(), 1);
        drop(jobs);
        engine.join().unwrap();
    }

    #[test]
    fn work_on_the_big_stack_survives_a_panic() {
        assert_eq!(on_big_stack(|| Ok(1)), Ok(1));
        let failed: Result<(), ErrorDto> = on_big_stack(|| panic!("testpanikk"));
        assert_eq!(failed.unwrap_err().code, ENGINE_PANIC);
    }
}
