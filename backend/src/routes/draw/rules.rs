use crate::error::AppError;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Copy, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Banter {
    Off,
    Relaxed,
    Lively,
}

impl Banter {
    pub fn interval(self) -> Option<u64> {
        match self {
            Self::Off => None,
            Self::Relaxed => Some(18),
            Self::Lively => Some(6),
        }
    }
}

#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawRules {
    #[schema(minimum = 1, maximum = 10)]
    pub cycles: u8,
    #[schema(minimum = 5, maximum = 90)]
    pub choose_seconds: u16,
    #[schema(minimum = 15, maximum = 300)]
    pub draw_seconds: u16,
    #[schema(minimum = 2, maximum = 60)]
    pub reveal_seconds: u16,
    pub banter: Banter,
}

impl Default for DrawRules {
    fn default() -> Self {
        // Older clients never displayed the automatic conversation cost.
        Self {
            cycles: 1,
            choose_seconds: 20,
            draw_seconds: 60,
            reveal_seconds: 8,
            banter: Banter::Off,
        }
    }
}

impl DrawRules {
    pub fn validate(&self) -> Result<(), AppError> {
        if !(1..=10).contains(&self.cycles)
            || !(5..=90).contains(&self.choose_seconds)
            || !(15..=300).contains(&self.draw_seconds)
            || !(2..=60).contains(&self.reveal_seconds)
        {
            return Err(AppError::BadRequest(
                "请选择 1～10 局，选词 5～90 秒，作画 15～300 秒，揭晓 2～60 秒".into(),
            ));
        }
        Ok(())
    }
}
