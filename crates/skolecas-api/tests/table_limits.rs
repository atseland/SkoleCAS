//! API-5: ytterverdier i verditabellen.

use skolecas_api::Session;

#[test]
fn tiny_steps_and_huge_intervals_give_a_truncated_table() {
    let s = Session::new();
    for (start, end, step) in [(0.0, 1.0, 1e-300), (0.0, 1e20, 1.0), (0.0, 1e300, 1e-5)] {
        let table = s.table_values(&[], start, end, step).unwrap();
        assert!(table.truncated, "{start} {end} {step}");
        assert!(!table.rows.is_empty(), "{start} {end} {step}");
    }
}
