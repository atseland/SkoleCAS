//! Utseendevalgene fra egenskapsdialogen: strek, punktmerke, etikett, vilkår og låsing.

use serde::{Deserialize, Serialize};
use skolecas_expr::Expr;

use crate::{ObjectKind, Style};

/// Strekmønsteret.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Dash {
    /// Det objektet selv tilsier: heltrukken, stiplet rand for strenge ulikheter.
    #[default]
    Auto,
    Solid,
    Dashed,
    Dotted,
    DashDot,
}

/// Merket punkter tegnes med.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PointStyle {
    #[default]
    Dot,
    Ring,
    Cross,
    Square,
    Diamond,
}

/// Hva etiketten viser.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LabelContent {
    #[default]
    Name,
    NameAndValue,
    Value,
    Caption,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Look {
    pub dash: Dash,
    pub point_style: PointStyle,
    pub label_content: LabelContent,
    /// Fri bildetekst; brukes når etiketten viser bildeteksten.
    pub caption: String,
    /// Objektet vises bare når vilkåret er sant (`a > 2`). Vilkåret er ikke en avhengighet:
    /// slettes et objekt det viser til, vises objektet igjen.
    pub condition: Option<Expr>,
    /// Kan ikke dras.
    pub fixed: bool,
    /// Kan ikke velges i grafikkvisningen.
    pub unselectable: bool,
    /// Likningen til et kjeglesnitt vises på generell form i stedet for standardform.
    pub general_form: bool,
    /// Objektet etterlater et spor når det flytter seg.
    pub trace: bool,
    /// Stoppunkt i konstruksjonsforklaringen.
    pub breakpoint: bool,
    /// Farge regnet ut av andre objekter; går foran den faste.
    pub color_rule: Option<crate::ColorRule>,
}

impl Look {
    /// Uttrykkene utseendet regnes ut av: vilkåret og fargekanalene.
    pub(crate) fn expressions(&self) -> impl Iterator<Item = &Expr> {
        self.condition
            .iter()
            .chain(self.color_rule.iter().flat_map(crate::actions::ColorRule::channels))
    }

    pub(crate) fn expressions_mut(&mut self) -> impl Iterator<Item = &mut Expr> {
        self.condition
            .iter_mut()
            .chain(self.color_rule.iter_mut().flat_map(crate::actions::ColorRule::channels_mut))
    }
}

/// Hvilke nye objekter som får etikett.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Labeling {
    /// Punkter og vinkler.
    #[default]
    Automatic,
    PointsOnly,
    Off,
}

impl Labeling {
    pub(crate) fn apply(self, kind: ObjectKind, mut style: Style) -> Style {
        style.label_visible = match self {
            Labeling::Automatic => style.label_visible,
            Labeling::PointsOnly => kind == ObjectKind::Point,
            Labeling::Off => false,
        };
        style
    }
}
