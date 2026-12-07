//! Det som ikke kan leses igjen, skal oppdages før det lagres.

use skolecas_expr::Expr;
use skolecas_geo::Construction;

#[test]
fn records_that_cannot_be_read_back_are_found_before_saving() {
    std::thread::Builder::new().stack_size(64 << 20).spawn(check).unwrap().join().unwrap();
}

fn check() {
    let mut c = Construction::new();
    c.input(c.parse("a = 2").unwrap()).unwrap();
    Construction::check_records(&c.export().unwrap()).unwrap();
    // Programmet kan bygge uttrykk dypere enn det noen kan skrive inn, eller lese igjen.
    let deep = (0..1600).fold(Expr::symbol("a"), |e, _| Expr::call("sqrt", vec![e]));
    c.input(Expr::Assign {
        name: "dyp".to_owned(),
        params: None,
        value: Box::new(deep),
        domain: None,
    })
    .unwrap();
    let records = c.export().unwrap();
    let error = Construction::check_records(&records).unwrap_err();
    assert_eq!(error.name, "dyp");
    assert!(Construction::import(&records, Vec::new()).is_err());
}
