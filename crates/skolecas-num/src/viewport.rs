//! Utsnittet det tegnes i.

use serde::{Deserialize, Serialize};

/// Et utsnitt i verdenskoordinater og størrelsen på skjermflaten i piksler.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Viewport {
    pub xmin: f64,
    pub xmax: f64,
    pub ymin: f64,
    pub ymax: f64,
    pub px_width: f64,
    pub px_height: f64,
}

impl Viewport {
    /// Endelige, ikke-tomme intervaller og positiv skjermstørrelse.
    pub fn is_valid(&self) -> bool {
        let span_x = self.xmax - self.xmin;
        let span_y = self.ymax - self.ymin;
        span_x > 0.0
            && span_x.is_finite()
            && span_y > 0.0
            && span_y.is_finite()
            && self.px_width > 0.0
            && self.px_width.is_finite()
            && self.px_height > 0.0
            && self.px_height.is_finite()
    }
}
