//! Sammenslåing av dra- og gliderkommandoer i motorkøen. Henger motoren etter pekeren, trengs bare
//! den nyeste posisjonen: en eldre kommando for samme objekt i samme bevegelse hoppes over og får
//! svaret til den nyere. Alt annet kjøres i den rekkefølgen det kom.

use std::collections::VecDeque;

use serde_json::Value;

/// Kommandoer som setter en absolutt verdi, så en nyere helt erstatter en eldre.
const SUPERSEDABLE: [&str; 5] =
    ["set_slider", "move_point", "drag_object", "space_move_point", "move_slider"];

/// Kommandoer som bare leser. En eldre bevegelse kan hoppes over selv om de står imellom.
const READS: [&str; 9] = [
    "objects",
    "cas_rows",
    "document_state",
    "draw_list",
    "scene3",
    "sheet_view",
    "pick",
    "tool_preview",
    "suggestions",
];

/// Én motorkommando i kø, med dem som venter på svaret.
pub struct Job<R> {
    pub command: String,
    pub args: Value,
    pub replies: Vec<R>,
}

/// Erstatter `newer` virkningen av `older`?
fn supersedes<R>(newer: &Job<R>, older: &Job<R>) -> bool {
    let same = |key: &str| {
        let value = older.args.get(key);
        value.is_some_and(|v| !v.is_null()) && value == newer.args.get(key)
    };
    SUPERSEDABLE.contains(&older.command.as_str())
        && older.command == newer.command
        && same("id")
        // Uten bevegelsesnummer er hver kommando sitt eget angresteg.
        && same("gesture")
}

/// Den nyere kommandoen i køen som gjør `job` overflødig.
fn successor<R>(job: &Job<R>, queue: &VecDeque<Job<R>>) -> Option<usize> {
    for (at, next) in queue.iter().enumerate() {
        if supersedes(next, job) {
            return Some(at);
        }
        if !READS.contains(&next.command.as_str()) {
            return None;
        }
    }
    None
}

/// Neste kommando som skal utføres. Overflødige kommandoer gir fra seg svarmottakerne sine til
/// den som erstatter dem.
pub fn next<R>(queue: &mut VecDeque<Job<R>>) -> Option<Job<R>> {
    loop {
        let mut job = queue.pop_front()?;
        match successor(&job, queue) {
            Some(at) => queue[at].replies.append(&mut job.replies),
            None => return Some(job),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn slide(id: u64, value: f64, gesture: Option<u64>, reply: u32) -> Job<u32> {
        let args = json!({ "id": id, "value": value, "gesture": gesture });
        Job { command: "set_slider".to_owned(), args, replies: vec![reply] }
    }

    fn other(command: &str, reply: u32) -> Job<u32> {
        Job { command: command.to_owned(), args: json!({}), replies: vec![reply] }
    }

    fn run(jobs: Vec<Job<u32>>) -> Vec<(String, Vec<u32>)> {
        let mut queue = jobs.into_iter().collect();
        std::iter::from_fn(|| next(&mut queue)).map(|j| (j.command, j.replies)).collect()
    }

    fn replies(jobs: Vec<Job<u32>>) -> Vec<Vec<u32>> {
        run(jobs).into_iter().map(|(_, r)| r).collect()
    }

    #[test]
    fn only_the_latest_position_runs_and_everyone_gets_an_answer() {
        let queued =
            vec![slide(1, 1.0, Some(5), 1), slide(1, 2.0, Some(5), 2), slide(1, 3.0, Some(5), 3)];
        let mut queue: VecDeque<_> = queued.into_iter().collect();
        let job = next(&mut queue).expect("en kommando");
        assert_eq!(job.args["value"], 3.0);
        assert_eq!(job.replies, [3, 2, 1]);
        assert!(next(&mut queue).is_none());
    }

    #[test]
    fn reads_in_between_keep_their_place() {
        let order = run(vec![
            slide(1, 1.0, Some(5), 1),
            other("objects", 2),
            slide(1, 2.0, Some(5), 3),
            other("draw_list", 4),
        ]);
        let names: Vec<&str> = order.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(names, ["objects", "set_slider", "draw_list"]);
        assert_eq!(order[1].1, [3, 1]);
    }

    #[test]
    fn other_changes_are_never_crossed() {
        for barrier in [other("undo", 2), other("end_gesture", 2), slide(2, 0.0, Some(6), 2)] {
            let kept = replies(vec![slide(1, 1.0, Some(5), 1), barrier, slide(1, 2.0, Some(5), 3)]);
            assert_eq!(kept, [vec![1], vec![2], vec![3]]);
        }
    }

    #[test]
    fn different_gestures_objects_and_single_steps_are_kept() {
        for (a, b) in [
            (slide(1, 1.0, Some(5), 1), slide(1, 2.0, Some(6), 2)),
            (slide(1, 1.0, Some(5), 1), slide(2, 2.0, Some(5), 2)),
            (slide(1, 1.0, None, 1), slide(1, 2.0, None, 2)),
            (other("eval_input", 1), other("eval_input", 2)),
        ] {
            assert_eq!(replies(vec![a, b]), [vec![1], vec![2]]);
        }
    }
}
