//! Sammenslåing av dra- og gliderkommandoer i motorkøen. Henger motoren etter pekeren, trengs bare
//! den nyeste posisjonen: en eldre kommando for samme objekt i samme bevegelse hoppes over og får
//! svaret til den nyere. Det samme gjelder tegninger av samme visning når bare lesinger står
//! imellom. Alt annet kjøres i den rekkefølgen det kom.

use std::collections::VecDeque;

use serde_json::Value;
use skolecas_api::contract::{READ_COMMANDS, SUPERSEDABLE_COMMANDS, SUPERSEDABLE_READS};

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
    let command = older.command.as_str();
    if older.command != newer.command {
        return false;
    }
    if SUPERSEDABLE_READS.contains(&command) {
        // En nyere tegning av samme visning; utsnittet kan være et annet.
        return same("view");
    }
    SUPERSEDABLE_COMMANDS.contains(&command)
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
        if !READ_COMMANDS.contains(&next.command.as_str()) {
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
    fn newer_reading_commands_do_not_stop_the_merging() {
        for read in ["a11y_view", "trace_info", "protocol", "table_values"] {
            let kept =
                replies(vec![slide(1, 1.0, Some(5), 1), other(read, 2), slide(1, 2.0, Some(5), 3)]);
            assert_eq!(kept, [vec![2], vec![3, 1]], "{read}");
        }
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

    fn draw(view: &str, xmin: f64, reply: u32) -> Job<u32> {
        let args = json!({ "view": view, "viewport": { "xmin": xmin } });
        Job { command: "draw_list".to_owned(), args, replies: vec![reply] }
    }

    #[test]
    fn only_the_newest_drawing_of_a_view_runs() {
        let mut queue: VecDeque<_> =
            [draw("graphics", 0.0, 1), other("objects", 2), draw("graphics", 1.0, 3)].into();
        let names: Vec<_> = std::iter::from_fn(|| next(&mut queue))
            .map(|j| (j.command, j.args["viewport"]["xmin"].clone(), j.replies))
            .collect();
        assert_eq!(
            names,
            [
                ("objects".to_owned(), serde_json::Value::Null, vec![2]),
                ("draw_list".to_owned(), json!(1.0), vec![3, 1]),
            ]
        );
    }

    #[test]
    fn drawings_of_other_views_or_across_changes_are_kept() {
        let other_view = replies(vec![draw("graphics", 0.0, 1), draw("graphics2", 1.0, 2)]);
        assert_eq!(other_view, [vec![1], vec![2]]);
        let across = replies(vec![
            draw("graphics", 0.0, 1),
            slide(1, 1.0, Some(5), 2),
            draw("graphics", 1.0, 3),
        ]);
        assert_eq!(across, [vec![1], vec![2], vec![3]]);
    }
}
