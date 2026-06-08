use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TimeOrientation {
    PresentContact,
    PastIrreversible,
    FutureThreat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AffectiveState {
    WarmContact,
    SelfBlamePain,
    VigilantFear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RelationMode {
    OpenChannel,
    RepairRupture,
    SeekSafety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Agency {
    Mutual,
    SelfCausal,
    ExternalUncertain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ActionTendency {
    Greet,
    Repair,
    Protect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LanguageFrame {
    pub time: TimeOrientation,
    pub affect: AffectiveState,
    pub relation: RelationMode,
    pub agency: Agency,
    pub action: ActionTendency,
}

impl LanguageFrame {
    pub const GREETING: Self = Self {
        time: TimeOrientation::PresentContact,
        affect: AffectiveState::WarmContact,
        relation: RelationMode::OpenChannel,
        agency: Agency::Mutual,
        action: ActionTendency::Greet,
    };

    pub const REGRET: Self = Self {
        time: TimeOrientation::PastIrreversible,
        affect: AffectiveState::SelfBlamePain,
        relation: RelationMode::RepairRupture,
        agency: Agency::SelfCausal,
        action: ActionTendency::Repair,
    };

    pub const FEAR: Self = Self {
        time: TimeOrientation::FutureThreat,
        affect: AffectiveState::VigilantFear,
        relation: RelationMode::SeekSafety,
        agency: Agency::ExternalUncertain,
        action: ActionTendency::Protect,
    };

    pub fn label(self) -> &'static str {
        match self.action {
            ActionTendency::Greet => "frame:greeting/contact/greet",
            ActionTendency::Repair => "frame:regret/rupture/repair",
            ActionTendency::Protect => "frame:fear/threat/protect",
        }
    }

    pub fn all() -> [Self; 3] {
        [Self::GREETING, Self::REGRET, Self::FEAR]
    }
}
