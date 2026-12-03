//! Treffsøk for pekeverktøyene.

use crate::geom::{self, Point2};
use crate::graph;
use crate::{Construction, GeoObject, GeoValue, ObjectId};

impl Construction {
    /// Avstanden fra `p` til det som tegnes for objektet, også for grafer innenfor `tolerance`.
    pub(crate) fn distance_to(&self, id: ObjectId, p: Point2, tolerance: f64) -> Option<f64> {
        let object = self.get(id)?;
        if object.kind.is_sampled() {
            return graph::distance(&self.state, id, p, tolerance);
        }
        match &object.value {
            GeoValue::List(items) => {
                items.iter().filter_map(|v| v.distance_to(p)).min_by(f64::total_cmp)
            }
            value => value.distance_to(p),
        }
    }

    /// Prioritet (lavest vinner) og avstand, eller `None` utenfor toleransen.
    fn score(&self, object: &GeoObject, p: Point2, tolerance: f64) -> Option<(u8, f64)> {
        let rank = match object.value {
            GeoValue::Point(_) | GeoValue::List(_) => 0,
            GeoValue::Polygon(_) => 2,
            _ => 1,
        };
        match self.distance_to(object.id, p, tolerance) {
            Some(d) if d <= tolerance => Some((rank, d)),
            // Inne i en mangekant: treff, men bak alt annet.
            _ => object
                .value
                .as_polygon()
                .filter(|points| geom::polygon_contains(points, p))
                .map(|_| (3, 0.0)),
        }
    }

    /// Synlige objekter innenfor `tolerance` (verdenskoordinater) fra punktet, det mest sannsynlige
    /// først: punkter, så linjer og kurver, så mangekantkanter og til slutt mangekantflater.
    /// Tall og vinkler er ikke med.
    pub fn hit_test(&self, x: f64, y: f64, tolerance: f64) -> Vec<ObjectId> {
        let p = Point2::new(x, y);
        let mut hits: Vec<(u8, f64, u8, ObjectId)> = self
            .objects()
            .filter(|o| !o.style.look.unselectable && self.is_shown(o.id))
            .filter_map(|o| {
                self.score(o, p, tolerance).map(|(rank, d)| (rank, d, o.style.layer, o.id))
            })
            .collect();
        // Likt treff: øverste lag, deretter nyeste objekt.
        hits.sort_by(|a, b| {
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(b.2.cmp(&a.2)).then(b.3.cmp(&a.3))
        });
        hits.into_iter().map(|h| h.3).collect()
    }
}
