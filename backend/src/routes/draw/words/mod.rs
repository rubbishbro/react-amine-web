use serde::{Deserialize, Serialize};
use std::{collections::HashSet, sync::LazyLock};
use utoipa::ToSchema;

#[derive(Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Mixed,
    School,
    Animals,
    Food,
    Items,
    Actions,
    Jobs,
    Idioms,
}

#[derive(Deserialize)]
struct Dictionary {
    words: Vec<Word>,
}

#[derive(Deserialize)]
pub(super) struct Word {
    pub word: String,
    #[serde(default)]
    pub alias: Vec<String>,
}

fn normalized(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

impl Word {
    pub fn matches(&self, text: &str, exact: bool) -> bool {
        let input = normalized(text);
        std::iter::once(&self.word).chain(&self.alias).any(|s| {
            let word = normalized(s);
            !word.is_empty()
                && if exact {
                    input == word
                } else {
                    input.contains(&word)
                }
        })
    }
}

impl Theme {
    pub fn label(self) -> &'static str {
        match self {
            Self::Mixed => "混合题库（校园、动物、美食、物品、动作、职业、成语）",
            Self::School => "校园日常",
            Self::Animals => "动物世界",
            Self::Food => "美食厨房",
            Self::Items => "生活百物",
            Self::Actions => "动作挑战",
            Self::Jobs => "职业猜想",
            Self::Idioms => "四字成语",
        }
    }

    pub(super) fn deck(self) -> Vec<&'static Word> {
        static BANKS: LazyLock<[Vec<Word>; 7]> = LazyLock::new(|| {
            [
                include_str!("school-items.json"),
                include_str!("animals.json"),
                include_str!("food.json"),
                include_str!("items.json"),
                include_str!("actions.json"),
                include_str!("jobs.json"),
                include_str!("idioms.json"),
            ]
            .map(|data| {
                serde_json::from_str::<Dictionary>(data)
                    .expect("bundled dictionary")
                    .words
            })
        });
        let bank = match self {
            Self::Mixed => {
                let mut seen = HashSet::new();
                return BANKS
                    .iter()
                    .flatten()
                    .filter(|w| seen.insert(&w.word))
                    .collect();
            }
            Self::School => 0,
            Self::Animals => 1,
            Self::Food => 2,
            Self::Items => 3,
            Self::Actions => 4,
            Self::Jobs => 5,
            Self::Idioms => 6,
        };
        BANKS[bank].iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_has_three_choices_even_on_the_last_turn() {
        for theme in [
            Theme::Mixed,
            Theme::School,
            Theme::Animals,
            Theme::Food,
            Theme::Items,
            Theme::Actions,
            Theme::Jobs,
            Theme::Idioms,
        ] {
            let deck = theme.deck();
            let mut seen = HashSet::new();
            for w in &deck {
                assert!(!normalized(&w.word).is_empty() && w.word.chars().count() <= 32);
                for term in std::iter::once(&w.word).chain(&w.alias) {
                    assert!(seen.insert(normalized(term)), "duplicate {term}");
                }
            }
            assert!(deck.len() >= super::super::SEATS * 10 + 2);
        }
    }
}
