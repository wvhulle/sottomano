use crate::group_indicators::indicator_group_interaction::IndicatorGroupInteraction;

#[derive(Debug, Clone)]
pub enum IndicatorGesture {
    Inert,
    Performs {
        description: &'static str,
        message: Box<IndicatorGroupInteraction>,
    },
}

impl IndicatorGesture {
    #[must_use]
    pub const fn description(&self) -> Option<&'static str> {
        match self {
            IndicatorGesture::Inert => None,
            IndicatorGesture::Performs { description, .. } => Some(*description),
        }
    }
}

#[derive(Debug, Clone)]
pub struct IndicatorGestures {
    pub left: IndicatorGesture,
    pub right: IndicatorGesture,
    pub middle: IndicatorGesture,
}

impl IndicatorGestures {
    #[must_use]
    pub const fn inert() -> Self {
        Self {
            left: IndicatorGesture::Inert,
            right: IndicatorGesture::Inert,
            middle: IndicatorGesture::Inert,
        }
    }
}
