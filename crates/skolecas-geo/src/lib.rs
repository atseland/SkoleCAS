//! Geometrikjerne: objektgraf med avhengigheter, skjæringer og konstruksjoner.
//!
//! Foreløpig bare et skall med grunntyper.

// Koblet opp for kommende arbeid, så avhengighetsretningen ligger fast.
use skolecas_num as _;

use serde::{Deserialize, Serialize};

/// Identifikator for et objekt i konstruksjonen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ObjectId(pub u64);

/// Et punkt i planet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

impl Point2 {
    pub fn new(x: f64, y: f64) -> Self {
        Point2 { x, y }
    }

    pub fn distance(self, other: Point2) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance() {
        assert_eq!(Point2::new(0.0, 0.0).distance(Point2::new(3.0, 4.0)), 5.0);
    }

    #[test]
    fn ids_are_ordered() {
        assert!(ObjectId(1) < ObjectId(2));
    }
}
