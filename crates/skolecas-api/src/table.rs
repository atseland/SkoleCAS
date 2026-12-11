//! Verditabellen: funksjonsverdier og punkter skrevet inn for hånd.

use crate::wire::{arguments, reply};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use skolecas_expr::Message;
use skolecas_expr::msg;
use skolecas_expr::{Expr, Number, UnaryOp, to_text};
use skolecas_geo::{Construction, Definition, GeoObject, ObjectId, ObjectKind};

use crate::errors::geo_error;
use crate::format::{decimal_text, field_value};

use crate::{ErrorDto, Host, Session};

/// Flest rader i en verditabell.
const MAX_ROWS: usize = 1000;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FunctionDto {
    pub id: u64,
    pub name: String,
    /// Navnet på variabelen.
    pub variable: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TableRow {
    pub x: String,
    /// Én verdi per funksjon; `?` der den ikke er definert.
    pub values: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct TableDto {
    pub columns: Vec<FunctionDto>,
    pub rows: Vec<TableRow>,
    /// Det var flere rader enn tabellen viser.
    pub truncated: bool,
}

/// En liste med punkter skrevet rett ut, redigert som tabell.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ManualTable {
    pub id: u64,
    pub name: String,
    pub rows: Vec<[String; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualReply {
    /// Listen punktene ligger i; `None` når tabellen er tom.
    pub id: Option<u64>,
    pub error: Option<ErrorDto>,
}

/// Funksjoner av én variabel.
fn function(o: &GeoObject) -> Option<FunctionDto> {
    let Some(Expr::Assign { params: Some(params), .. }) = o.definition.expr() else {
        return None;
    };
    let [variable] = params.as_slice() else { return None };
    (o.kind == ObjectKind::Function).then(|| FunctionDto {
        id: o.id.0,
        name: o.name.clone(),
        variable: variable.clone(),
        color: o.style.color.clone(),
    })
}

/// Et tall skrevet rett ut, eventuelt med minus foran.
pub(crate) fn literal(e: &Expr) -> bool {
    match e {
        Expr::Number(_) => true,
        Expr::Unary { op: UnaryOp::Neg, expr } => literal(expr),
        _ => false,
    }
}

fn manual(o: &GeoObject) -> Option<ManualTable> {
    let Definition::Expression(Expr::List(items)) = &o.definition else { return None };
    let rows = items
        .iter()
        .map(|item| match item {
            Expr::Tuple(pair) => match pair.as_slice() {
                [x, y] if literal(x) && literal(y) => Some([to_text(x), to_text(y)]),
                _ => None,
            },
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    (!rows.is_empty()).then(|| ManualTable { id: o.id.0, name: o.name.clone(), rows })
}

fn number(value: f64) -> Option<Expr> {
    let magnitude = value.abs();
    let expr = if magnitude.fract() == 0.0 && magnitude < 1e15 {
        Expr::int(magnitude as i64)
    } else {
        Expr::Number(Number::decimal(magnitude)?)
    };
    Some(if value < 0.0 { Expr::negate(expr) } else { expr })
}

/// Verdien i et felt, se [`field_value`]. Feilen forklarer et komma brukt som desimaltegn, og
/// sier ellers `invalid`.
fn read_field(c: &Construction, text: &str, invalid: &ErrorDto) -> Result<f64, ErrorDto> {
    field_value(c, text).filter(|v| v.is_finite()).ok_or_else(|| match c.parse(text.trim()).err() {
        Some(e) if e.decimal_comma().is_some() => e.message.into(),
        _ => invalid.clone(),
    })
}

pub(crate) fn field(c: &Construction, text: &str) -> Result<Expr, ErrorDto> {
    let invalid = ErrorDto::from(msg!("tableNumber"));
    let value = read_field(c, text, &invalid)?;
    number(value).ok_or(invalid)
}

fn interval_error() -> ErrorDto {
    ErrorDto::from(msg!("tableInterval"))
}

impl Session {
    pub fn table_functions(&self) -> Vec<FunctionDto> {
        self.construction().objects().filter_map(function).collect()
    }

    /// Verdiene til funksjonene for `x` fra `start` til `end` med steget `step`.
    pub fn table_values(
        &self,
        ids: &[u64],
        start: f64,
        end: f64,
        step: f64,
    ) -> Result<TableDto, ErrorDto> {
        let _format = self.format_scope();
        let steps = (end - start) / step;
        if !(start.is_finite()
            && end.is_finite()
            && step.is_finite()
            && step != 0.0
            && steps.is_finite()
            && steps >= 0.0)
        {
            return Err(interval_error());
        }
        let c = self.construction();
        let columns: Vec<FunctionDto> =
            ids.iter().filter_map(|id| c.get(ObjectId(*id)).and_then(function)).collect();
        // Begrenses før omgjøringen: et bitte lite steg gir flere rader enn en `usize` rommer.
        let wanted = (steps + 1e-9).floor().min(MAX_ROWS as f64) as usize + 1;
        let rows = (0..wanted.min(MAX_ROWS))
            .map(|i| {
                let x = start + step * i as f64;
                // Avrundingsrester rundt null gir ellers tall som 1e-17.
                let x = if x.abs() < step.abs() * 1e-9 { 0.0 } else { x };
                let values = columns
                    .iter()
                    .map(|f| {
                        decimal_text(c.eval_function(ObjectId(f.id), &[x]).unwrap_or(f64::NAN))
                    })
                    .collect();
                TableRow { x: decimal_text(x), values }
            })
            .collect();
        Ok(TableDto { columns, rows, truncated: wanted > MAX_ROWS })
    }

    pub fn table_manual(&self) -> Vec<ManualTable> {
        self.construction().objects().filter_map(manual).collect()
    }

    /// Skriv punktene i en manuell tabell til listen `id`, eller til en ny. Rader der begge feltene
    /// er tomme hoppes over; uten punkter slettes listen.
    pub fn table_manual_set(
        &mut self,
        id: Option<u64>,
        rows: &[[String; 2]],
    ) -> Result<Option<u64>, ErrorDto> {
        let c = self.construction();
        let existing = id.filter(|id| c.get(ObjectId(*id)).and_then(manual).is_some());
        let mut points = Vec::new();
        for [x, y] in rows.iter().take(MAX_ROWS) {
            if x.trim().is_empty() && y.trim().is_empty() {
                continue;
            }
            points.push(Expr::Tuple(vec![field(c, x)?, field(c, y)?]));
        }
        if let Some(id) = existing.filter(|_| points.is_empty()) {
            // Raden som eier listen går med (M13), som når raden slettes.
            let rows = crate::document::rows(self.construction());
            let owner = rows.iter().position(|r| r.graphics == Some(ObjectId(id)));
            let gone = match owner {
                Some(i) => self.cas_delete(i + 1),
                None => self.construction_mut().delete(ObjectId(id)).is_ok(),
            };
            return if gone { Ok(None) } else { Err(msg!("notFound").into()) };
        }
        let c = self.construction_mut();
        let result = match existing.map(ObjectId) {
            Some(id) => c.edit_input(id, Expr::List(points)).map(|()| Some(id.0)),
            None if points.is_empty() => Ok(None),
            None => c.input(Expr::List(points)).map(|ids| ids.first().map(|id| id.0)),
        };
        result.map_err(|e| geo_error(&e, None).into())
    }

    /// Verdiene i en rekke tallfelt, i samme rekkefølge.
    pub fn number_fields(&self, texts: &[String]) -> Result<Vec<f64>, ErrorDto> {
        let invalid = ErrorDto::from(msg!("fieldNumber"));
        texts.iter().map(|t| read_field(self.construction(), t, &invalid)).collect()
    }
}

/// Et tallfelt slik det sendes: teksten brukeren skrev, eller tallet.
#[derive(Deserialize)]
#[serde(untagged)]
enum Typed {
    Number(f64),
    Text(String),
}

#[derive(Deserialize)]
struct Values {
    ids: Vec<u64>,
    start: Typed,
    end: Typed,
    step: Typed,
}

#[derive(Deserialize)]
struct Texts {
    texts: Vec<String>,
}

#[derive(Serialize)]
struct Numbers {
    #[serde(skip_serializing_if = "Option::is_none")]
    values: Option<Vec<f64>>,
    error: Option<ErrorDto>,
}

#[derive(Deserialize)]
struct Manual {
    id: Option<u64>,
    rows: Vec<[String; 2]>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "camelCase")]
enum TableReply {
    Ok { table: TableDto },
    Error { error: ErrorDto },
}

/// Er kommandoen en av modulens?
pub(crate) fn handles(command: &str) -> bool {
    command.starts_with("table_") || command == "number_fields"
}

pub(crate) fn rpc(host: &mut Host, command: &str, args: Value) -> Result<Value, Message> {
    let s = &mut host.session;
    match command {
        "table_functions" => reply(s.table_functions()),
        "number_fields" => {
            let a: Texts = arguments(args)?;
            reply(match s.number_fields(&a.texts) {
                Ok(values) => Numbers { values: Some(values), error: None },
                Err(error) => Numbers { values: None, error: Some(error) },
            })
        }
        "table_values" => {
            let a: Values = arguments(args)?;
            let read = |typed: &Typed| match typed {
                Typed::Number(value) => Ok(*value),
                Typed::Text(text) => read_field(s.construction(), text, &interval_error()),
            };
            let table = read(&a.start)
                .and_then(|start| s.table_values(&a.ids, start, read(&a.end)?, read(&a.step)?));
            reply(match table {
                Ok(table) => TableReply::Ok { table },
                Err(error) => TableReply::Error { error },
            })
        }
        "table_manual" => reply(s.table_manual()),
        "table_manual_set" => {
            let a: Manual = arguments(args)?;
            reply(match s.table_manual_set(a.id, &a.rows) {
                Ok(id) => ManualReply { id, error: None },
                Err(error) => ManualReply { id: a.id, error: Some(error) },
            })
        }
        other => Err(msg!("rpc.unknownCommand", name = other)),
    }
}
