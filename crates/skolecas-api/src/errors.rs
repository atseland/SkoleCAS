//! Feilkodene grensesnittet oversetter.

use skolecas_expr::{Expr, decimal_comma_of, find_decimal_comma};
use skolecas_geo::GeoError;

use crate::ErrorDto;

pub(crate) fn error(code: &str, name: Option<&str>) -> ErrorDto {
    let quoted = name.map(|n| format!(" «{n}»")).unwrap_or_default();
    let message = match code {
        "unknownName" => format!("Ukjent navn{quoted}."),
        "unknownFunction" => format!("Ukjent funksjon{quoted}."),
        "arity" => format!("Feil antall argumenter til{quoted}."),
        "circular" => format!("Definisjonen av{quoted} viser til seg selv."),
        "nameTaken" => format!("Navnet{quoted} er allerede i bruk."),
        "invalidName" => format!("Navnet{quoted} kan ikke brukes."),
        // --- kommandonavn ---
        "reservedName" => {
            format!("Navnet{quoted} er en kommando og kan ikke brukes på et objekt.")
        }
        "unknownRow" => format!("Det finnes ingen tidligere rad{quoted}."),
        "tooLarge" => "Uttrykket blir for stort.".to_owned(),
        "notFound" => "Objektet finnes ikke.".to_owned(),
        "noAnswer" => "Det finnes ingen tidligere svar.".to_owned(),
        "invalidRange" => "Glideren må ha minst < størst og et positivt steg.".to_owned(),
        _ => "Kan ikke regne ut dette som et tall.".to_owned(),
    };
    ErrorDto { code: code.to_owned(), name: name.map(str::to_owned), message }
}

// --- tallformat ---
/// Feilen med en ferdig skrevet melding. Forklaringen om desimaltegn har sin egen kode, så
/// grensesnittet kan oversette den.
pub(crate) fn written(code: &str, message: String) -> ErrorDto {
    let comma = decimal_comma_of(&message).map(str::to_owned);
    let code = if comma.is_some() { "decimalComma" } else { code };
    ErrorDto { code: code.to_owned(), name: comma, message }
}

/// Feil antall argumenter kommer ofte av at komma er brukt som desimaltegn i `source`; da er det
/// det som skal sies.
pub(crate) fn explained(error: ErrorDto, source: &str) -> ErrorDto {
    let arity = error.code == "arity" || error.message.contains("antall argumenter");
    match arity.then(|| find_decimal_comma(source)).flatten() {
        Some(comma) => written(&error.code, comma.message()),
        None => error,
    }
}
// --- /tallformat ---

/// Feilen fra objektmodellen; `own` er navnet på objektet som ble endret, når det er kjent.
pub(crate) fn geo_error(e: &GeoError, own: Option<&str>) -> ErrorDto {
    match e {
        GeoError::UnknownName(n) => error("unknownName", Some(n)),
        GeoError::UnknownFunction(n) => error("unknownFunction", Some(n)),
        GeoError::Arity(n) => error("arity", Some(n)),
        GeoError::Cycle => error("circular", own),
        GeoError::NameInUse(n) => error("nameTaken", Some(n)),
        GeoError::InvalidName(n) => error("invalidName", Some(n)),
        GeoError::ReservedName(n) => error("reservedName", Some(n)),
        GeoError::UnknownObject(_) => error("notFound", None),
        GeoError::InvalidExpression(message) if decimal_comma_of(message).is_some() => {
            written("invalid", message.clone())
        }
        // Meldingen fra den symbolske motoren er ferdig skrevet.
        GeoError::Symbolic(message) => {
            ErrorDto { code: "cas".to_owned(), name: None, message: message.clone() }
        }
        other => {
            let mut message = other.to_string();
            if let Some(first) = message.chars().next() {
                message.replace_range(..first.len_utf8(), &first.to_uppercase().to_string());
            }
            ErrorDto { code: "invalid".to_owned(), name: None, message: format!("{message}.") }
        }
    }
}

// --- kommandonavn ---
/// `root(a, n)` er n-te rot, `Root(f)` nullpunktene: den ene skrivemåten med liten forbokstav og
/// ett argument er ment som den andre. `Some` med forklaringen når uttrykket har et slikt kall.
pub(crate) fn ambiguity(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::Call { name, args } if name == "root" && args.len() == 1 => Some(
            "«root(a, n)» med liten forbokstav er n-te rot og trenger to argumenter, for eksempel \
             root(8, 3). Mente du nullpunktene? Skriv Nullpunkt(f) eller Root(f).",
        ),
        other => other.children().into_iter().find_map(ambiguity),
    }
}
// --- /kommandonavn ---
