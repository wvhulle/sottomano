use serde::{Deserialize, Serialize};

use crate::spacing::Spacing;

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(
    default,
    deny_unknown_fields,
    bound(deserialize = "L: Deserialize<'de> + From<f32>")
)]
pub struct LineWidths<L = f32> {
    pub outlines_and_dividers: L,
    pub gauges_sliders_and_markers: L,
}

impl<L: From<f32>> Default for LineWidths<L> {
    fn default() -> Self {
        Self {
            outlines_and_dividers: L::from(1.0),
            gauges_sliders_and_markers: L::from(2.0),
        }
    }
}

impl LineWidths<Spacing> {
    #[must_use]
    pub fn resolve(self, em_px: f32) -> LineWidths {
        LineWidths {
            outlines_and_dividers: self.outlines_and_dividers.resolve(em_px),
            gauges_sliders_and_markers: self.gauges_sliders_and_markers.resolve(em_px),
        }
    }
}
