use std::path::PathBuf;
use serde::{Deserialize, Serialize};

use crate::error::{Error, QuizResult};

use super::Question;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Round {
    /// Rounds without a title don't get an intro slide.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    /// Players can go back to the previous questions of this round and change their answers, until the round is over.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    revisit_questions: bool,
    questions: Vec<Question>,
}

impl Round {
    pub fn title(&self) -> Option<&String> {
        self.title.as_ref()
    }

    pub fn description(&self) -> Option<&String> {
        self.description.as_ref()
    }

    pub fn revisit_questions(&self) -> bool {
        self.revisit_questions
    }

    pub fn questions(&self) -> &Vec<Question> {
        &self.questions
    }

    pub fn has_intro(&self) -> bool {
        self.title.is_some()
    }
}

/// Unknown fields are rejected in the whole config, so typos in settings don't go unnoticed.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    title: String,
    rounds: Vec<Round>,
}

impl Config {
    pub fn from(root: &PathBuf) -> QuizResult<Self> {
        let path = root.join("quiz.config");
        Self::parse(&std::fs::read_to_string(path)?)
    }

    fn parse(data: &str) -> QuizResult<Self> {
        let config: Config = serde_json::from_str(data)?;
        if config.rounds.is_empty() {
            return Err(Error::String("the quiz has no rounds".into()));
        }
        if let Some(i) = config.rounds.iter().position(|r| r.questions.is_empty()) {
            return Err(Error::String(format!("round {} has no questions", i + 1)));
        }
        Ok(config)
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn question_count(&self) -> usize {
        self.rounds.iter().map(|r| r.questions.len()).sum()
    }

    /// All questions of all rounds, in the order of their global question id.
    pub fn questions(&self) -> impl Iterator<Item = &Question> {
        self.rounds.iter().flat_map(|r| r.questions.iter())
    }

    pub fn question_at(&self, index: usize) -> Option<&Question> {
        self.questions().nth(index)
    }
    
    pub fn question(&self, title: &str) -> Option<(usize,&Question)> {
        self.questions().enumerate().find(|(_,q)| q.title() == title)
    }

    pub fn round_count(&self) -> usize {
        self.rounds.len()
    }

    pub fn rounds(&self) -> &Vec<Round> {
        &self.rounds
    }

    pub fn round(&self, index: usize) -> Option<&Round> {
        self.rounds.get(index)
    }

    /// Round index of the question with the given global id.
    pub fn round_of_question(&self, question: usize) -> Option<usize> {
        let mut first = 0;
        self.rounds.iter().position(|r| {
            first += r.questions.len();
            question < first
        })
    }

    /// Global id of the first question of the round.
    pub fn first_question_of_round(&self, round: usize) -> usize {
        self.rounds.iter().take(round).map(|r| r.questions.len()).sum()
    }
}

pub fn get_config(root: &str) -> Result<(PathBuf, Config),String> {
	let path = root.to_string();
	std::fs::canonicalize(&path)
		.map_err(|_| format!("Could not find quiz root: {}\n", path))
		.and_then(|root|{
			Config::from(&root)
				.map_err(|e| format!("Could not import quiz.config file: {}\n", e))
				.map(|config| (root, config))
		})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(title: &str) -> String {
        format!(r#"{{"title":"{}","grade_range":{{"min":0,"max":1}},"type_spec":"Open"}}"#, title)
    }

    #[test]
    fn question_ids_count_over_all_rounds() {
        let json = format!(r#"{{"title":"quiz","rounds":[
            {{"title":"Round 1","description":"d","questions":[{},{}]}},
            {{"title":"Round 2","questions":[{}]}}
        ]}}"#, q("a"), q("b"), q("c"));
        let config = Config::parse(&json).unwrap();
        assert_eq!(config.round_count(), 2);
        assert_eq!(config.question_count(), 3);
        assert_eq!(config.question("c").unwrap().0, 2);
        assert_eq!(config.round_of_question(1), Some(0));
        assert_eq!(config.round_of_question(2), Some(1));
        assert_eq!(config.round_of_question(3), None);
        assert_eq!(config.question_at(2).unwrap().title(), "c");
        assert_eq!(config.first_question_of_round(1), 2);
        assert_eq!(config.first_question_of_round(2), 3);

        // Backups contain the config, so it has to survive a round trip
        let restored: Config = serde_json::from_str(&serde_json::to_string(&config).unwrap()).unwrap();
        assert_eq!(restored.question_count(), 3);
        assert_eq!(restored.round(0).unwrap().description().unwrap(), "d");
    }

    #[test]
    fn rounds_without_title_have_no_intro() {
        let json = format!(r#"{{"title":"quiz","rounds":[{{"questions":[{},{}]}}]}}"#, q("a"), q("b"));
        let config = Config::parse(&json).unwrap();
        assert_eq!(config.round_count(), 1);
        assert_eq!(config.question_count(), 2);
        assert!(!config.round(0).unwrap().has_intro());
    }

    #[test]
    fn invalid_rounds_are_rejected() {
        assert!(Config::parse(r#"{"title":"quiz","rounds":[]}"#).is_err());
        assert!(Config::parse(r#"{"title":"quiz","rounds":[{"title":"r","questions":[]}]}"#).is_err());
        assert!(Config::parse(r#"{"title":"quiz"}"#).is_err());
        assert!(Config::parse(&format!(r#"{{"title":"quiz","questions":[{}]}}"#, q("a"))).is_err());

        // Typos in settings are reported instead of ignored
        let round = |settings: &str, question: &str| format!(r#"{{"title":"quiz","rounds":[{{{}"questions":[{}]}}]}}"#, settings, question);
        assert!(Config::parse(&round("", &q("a"))).is_ok());
        assert!(Config::parse(&round(r#""revisit_question":true,"#, &q("a"))).is_err());
        assert!(Config::parse(&round("", r#"{"title":"a","grade_range":{"min":0,"max":1},"type_spec":"Open","accepted_answer":["x"]}"#)).is_err());
        assert!(Config::parse(&round("", r#"{"title":"a","grade_range":{"min":0,"max":1},"type_spec":{"MultiChoice":{"options":["x"],"answers":0}}}"#)).is_err());
        assert!(Config::parse(&format!(r#"{{"title":"quiz","titel":"x","rounds":[{{"questions":[{}]}}]}}"#, q("a"))).is_err());
    }
}