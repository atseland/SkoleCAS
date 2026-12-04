//! Feilene på vei til grensesnittet.

use skolecas_doc::DocError;
use skolecas_expr::{Expr, Message, Param, find_decimal_comma, msg};
use skolecas_geo::{GeoError, LoadError};

/// Kodene som sier at et kall har feil antall argumenter.
const ARITY: [&str; 4] = ["arity", "cas.argumentCount", "geo.commandArity", "tool.arity"];

fn about_arity(m: &Message) -> bool {
    ARITY.iter().any(|code| m.is(code))
        || m.params.values().any(|p| matches!(p, Param::Message(inner) if about_arity(inner)))
}

/// Feil antall argumenter kommer ofte av at komma er brukt som desimaltegn i `source`; da er det
/// det som skal sies.
pub(crate) fn explained(error: Message, source: &str) -> Message {
    match about_arity(&error).then(|| find_decimal_comma(source)).flatten() {
        Some(comma) => comma.message(),
        None => error,
    }
}

/// Feilen fra objektmodellen; `own` er navnet på objektet som ble endret, når det er kjent.
pub(crate) fn geo_error(e: &GeoError, own: Option<&str>) -> Message {
    match (e, own) {
        (GeoError::Cycle, Some(name)) => msg!("circular", name = name),
        _ => e.message(),
    }
}

/// En feil som kan sendes videre som melding, til `map_err`.
pub(crate) trait Reason {
    fn reason(self) -> Message;
}

macro_rules! own_reasons {
    ($($type:ty),*) => {$(
        impl Reason for $type {
            fn reason(self) -> Message {
                self.message()
            }
        }
    )*};
}

own_reasons!(GeoError, DocError, LoadError);

/// Feil fra biblioteker: teksten deres sendes med som den er.
macro_rules! foreign_reasons {
    ($($type:ty),*) => {$(
        impl Reason for $type {
            fn reason(self) -> Message {
                msg!("raw", text = self.to_string())
            }
        }
    )*};
}

foreign_reasons!(serde_json::Error, std::io::Error, gif::EncodingError);

// --- kommandonavn ---
/// `root(a, n)` er n-te rot, `Root(f)` nullpunktene: den ene skrivemåten med liten forbokstav og
/// ett argument er ment som den andre. `Some` med forklaringen når uttrykket har et slikt kall.
pub(crate) fn ambiguity(expr: &Expr) -> Option<Message> {
    match expr {
        Expr::Call { name, args } if name == "root" && args.len() == 1 => {
            Some(msg!("rootAmbiguous"))
        }
        other => other.children().into_iter().find_map(ambiguity),
    }
}
// --- /kommandonavn ---
