//! Meldinger til brukeren: en kode med parametre.
//!
//! Tekstene står i grensesnittets språkfiler, `ui/src/i18n/errors/{nb,nn,en}.json`, under
//! nøkkelen `error.<kode>`. Bokmålsfilen bygges også inn her, så en melding kan vises uten
//! grensesnittet (tester, logger) og sendes med som reservetekst for en kode grensesnittet ikke
//! kjenner. Meldinger lages med [`msg!`](crate::msg), og `tests/messages.rs` sjekker at hver kode
//! i kildekoden finnes på alle språk med de samme parametrene.
//!
//! En parameter er data fra brukeren (et navn, et tall) eller en annen melding, aldri en ferdig
//! tekst på et språk.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Bokmålstekstene, innebygd i programmet.
const NB: &str = include_str!("../../../ui/src/i18n/errors/nb.json");

/// Skilletegnet mellom leddene i en [`Param::List`].
const SEPARATOR: &str = ", ";

/// En melding: koden grensesnittet oversetter, med verdiene den fylles ut med.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub code: Cow<'static, str>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<Cow<'static, str>, Param>,
}

/// En verdi i en melding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Param {
    /// Det samme på alle språk: et navn, et tall, noe brukeren har skrevet.
    Text(String),
    /// En del av meldingen som oversettes for seg.
    Message(Box<Message>),
    /// Flere verdier etter hverandre, skilt med komma.
    List(Vec<Param>),
}

impl Message {
    pub const fn new(code: &'static str) -> Self {
        Message { code: Cow::Borrowed(code), params: BTreeMap::new() }
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Param>) -> Self {
        self.params.insert(Cow::Borrowed(name), value.into());
        self
    }

    /// En hel setning (teksten slutter med punktum), ikke et ledd som kan settes inn i en annen.
    pub fn is_sentence(&self) -> bool {
        template(&self.code).is_some_and(|t| t.ends_with('.'))
    }

    pub fn is(&self, code: &str) -> bool {
        self.code == code
    }

    /// Parameteren `name`, når den er ren tekst.
    pub fn text_param(&self, name: &str) -> Option<&str> {
        match self.params.get(name)? {
            Param::Text(text) => Some(text),
            _ => None,
        }
    }
}

/// Bokmålsteksten til en kode.
pub fn template(code: &str) -> Option<&'static str> {
    static CATALOG: OnceLock<HashMap<String, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| serde_json::from_str(NB).expect("språkfilen med feiltekster er gyldig"))
        .get(&format!("error.{code}"))
        .map(String::as_str)
}

/// Bytt hver `{navn}` i malen med parameteren; ukjente navn blir stående.
fn fill(template: &str, params: &BTreeMap<Cow<'static, str>, Param>) -> String {
    let mut out = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let found = after.find('}').and_then(|end| Some((end, params.get(&after[..end])?)));
        match found {
            Some((end, value)) => {
                out.push_str(&value.to_string());
                rest = &after[end + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Meldingen på bokmål.
impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match template(&self.code) {
            Some(template) => f.write_str(&fill(template, &self.params)),
            None => f.write_str(&self.code),
        }
    }
}

impl fmt::Display for Param {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Param::Text(text) => f.write_str(text),
            Param::Message(message) => message.fmt(f),
            Param::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(SEPARATOR)?;
                    }
                    item.fmt(f)?;
                }
                Ok(())
            }
        }
    }
}

impl From<Message> for Param {
    fn from(message: Message) -> Self {
        Param::Message(Box::new(message))
    }
}

impl<T: Into<Param>> From<Vec<T>> for Param {
    fn from(items: Vec<T>) -> Self {
        Param::List(items.into_iter().map(Into::into).collect())
    }
}

macro_rules! text_params {
    ($($type:ty),*) => {$(
        impl From<$type> for Param {
            fn from(value: $type) -> Self {
                Param::Text(value.to_string())
            }
        }
    )*};
}

text_params!(String, &str, &String, char, usize, u8, u32, u64, i32, i64, f64);

/// Lag en [`Message`]: `msg!("unknownName", name = n)`. Koden må være skrevet ut, så testene
/// finner den.
impl std::error::Error for Message {}

#[macro_export]
macro_rules! msg {
    ($code:literal $(, $name:ident = $value:expr)* $(,)?) => {
        $crate::Message::new($code)$(.with(stringify!($name), $value))*
    };
}
