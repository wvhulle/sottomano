use super::NodePlace;

pub struct PlacedReading<'input, Reading> {
    pub reading: &'input Reading,
    pub place: NodePlace,
}

impl<Reading> Clone for PlacedReading<'_, Reading> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<Reading> Copy for PlacedReading<'_, Reading> {}
