use std::fs;
use std::path::PathBuf;

use super::record::{Record, clock, now};
use super::state::{EXAM_FILE, store};
use super::*;
use crate::appdata::AppData;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("skolecas-exam-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn dates() {
    assert_eq!(clock(0, 0), "1970-01-01 00:00:00 (UTC+00:00)");
    assert_eq!(clock(1_791_018_000_000, 60), "2026-10-03 10:00:00 (UTC+01:00)");
    assert_eq!(clock(951_782_400_000, -90), "2000-02-28 22:30:00 (UTC-01:30)");
}

#[test]
fn an_exam_survives_a_restart_and_is_logged() {
    let dir = folder("restart");
    let mut host = Host::new(Some(dir.clone()));
    host.session.eval_input("a = 1");
    let existing = dir.join("x.skcas");
    fs::create_dir_all(&dir).unwrap();
    host.save_to(existing.clone()).unwrap();
    host.start_exam(true, 60).unwrap();
    assert!(host.session.objects().is_empty());
    assert!(host.start_exam(true, 60).is_err());

    host.exam_event(ExamEventKind::FocusLost);
    host.exam_event(ExamEventKind::FocusLost);
    host.exam_event(ExamEventKind::FocusGained);
    // Fokus tapt bak en filvelger føres for seg, ikke blant de andre fokustapene.
    host.exam_dialog(true);
    host.exam_event(ExamEventKind::FocusLost);
    host.exam_dialog(false);
    assert_eq!(host.open(existing).unwrap_err(), crate::exam_policy::NO_OPENING);
    assert!(host.recent_files().is_empty());

    let mut host = Host::new(Some(dir.clone()));
    let status = host.exam_status();
    assert!(status.active && status.block_paste);
    assert_eq!((status.counts.focus_losses, status.counts.restarts), (1, 1));
    assert_eq!(status.counts.dialog_focus_losses, 1);
    let summary = host.end_exam().unwrap();
    assert_eq!(summary.counts.focus_losses, 1);
    assert!(host.exam_log().unwrap().contains("Fokus tapt: 1"));
    assert!(!Host::new(Some(dir.clone())).exam_active());
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn events_are_judged_by_when_they_happened() {
    let mut host = Host::new(None);
    host.start_exam(false, 0).unwrap();
    let before = now();
    host.exam_dialog(true);
    std::thread::sleep(std::time::Duration::from_millis(3));
    let during = now();
    std::thread::sleep(std::time::Duration::from_millis(3));
    host.exam_dialog(false);
    std::thread::sleep(std::time::Duration::from_millis(3));
    // Meldt inn etter at velgeren er borte, men skjedd mens den var framme.
    let status = host.exam_event_at(ExamEventKind::FocusLost, during);
    assert_eq!((status.counts.focus_losses, status.counts.dialog_focus_losses), (0, 1));
    // Et nytt fokustap etterpå telles selv om vinduet aldri meldte at fokus kom tilbake.
    let status = host.exam_event(ExamEventKind::FocusLost);
    assert_eq!((status.counts.focus_losses, status.counts.dialog_focus_losses), (1, 1));
    let status = host.exam_event(ExamEventKind::FocusGained);
    assert_eq!(status.counts.file_dialogs, 1);
    let status = host.exam_event_at(ExamEventKind::FocusLost, before.saturating_sub(10));
    assert_eq!(status.counts.focus_losses, 2);
}

#[test]
fn a_dialog_still_open_when_the_exam_ends_is_timed_up_to_the_end() {
    let mut host = Host::new(None);
    host.start_exam(false, 0).unwrap();
    host.exam_dialog(true);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let summary = host.end_exam().unwrap();
    let kinds: Vec<_> = summary.events.iter().map(|e| e.kind).collect();
    use ExamEventKind as K;
    assert_eq!(kinds, [K::Started, K::FileDialogOpened, K::FileDialogClosed, K::Ended]);
    assert!(summary.counts.dialog_seconds >= 1);
    // Velgeren lukkes etterpå; loggen røres ikke.
    host.exam_dialog(false);
    assert_eq!(host.exam_summary().unwrap().events.len(), 4);
}

#[test]
fn an_unarchived_log_is_picked_up_after_a_crash() {
    let dir = folder("unarchived");
    let record = Record { started: 1, ended: Some(2), ..Record::default() };
    store(&AppData::default(), &dir, &record).unwrap();
    let host = Host::new(Some(dir.clone()));
    assert!(!host.exam_active());
    assert!(host.exam_status().log_pending);
    let mut again = Host::new(Some(dir.clone()));
    assert!(again.exam_status().log_pending);
    again.exam_log_seen();
    assert!(!Host::new(Some(dir.clone())).exam_status().log_pending);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn a_log_that_cannot_be_written_keeps_the_exam_going() {
    let dir = folder("unwritable");
    let mut host = Host::new(Some(dir.clone()));
    host.start_exam(false, 0).unwrap();
    // En mappe der filen skal ligge, gjør at den ikke kan skrives.
    fs::remove_file(dir.join(EXAM_FILE)).unwrap();
    fs::create_dir(dir.join(EXAM_FILE)).unwrap();
    assert!(host.end_exam().is_err());
    assert!(host.exam_active());
    fs::remove_dir(dir.join(EXAM_FILE)).unwrap();
    assert_eq!(host.end_exam().unwrap().counts.restarts, 0);
    assert!(Host::new(Some(dir.clone())).exam_log().unwrap().contains("avsluttet"));
    let _ = fs::remove_dir_all(dir);
}
