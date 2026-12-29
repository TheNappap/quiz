
use serde::{Serialize, Deserialize};
use std::path::PathBuf;

fn stringify_answers(options: &Vec<String>, answers: &Vec<usize>) -> String {
	let mut first = true;
    answers.iter()
        .map(|i| options[*i].clone())
        .fold("".to_string(),|acc,opt| {
            acc + &match first {
                false => format!(", {}", opt),
                true => { first=false; opt },
            }
        })
}

fn deserialize_images<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<PathBuf>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(PathBuf),
        Many(Vec<PathBuf>),
    }
    Ok(match Option::<OneOrMany>::deserialize(deserializer)? {
        None => Vec::new(),
        Some(OneOrMany::One(p)) => vec![p],
        Some(OneOrMany::Many(v)) => v,
    })
}

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradeRange {
    min: usize,
    max: usize,
}

impl GradeRange {
    pub fn range(&self) -> std::ops::RangeInclusive<usize> {
        self.min..=self.max
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    title: String,
    /// Optional text shown to players instead of the title. The title stays the unique key of the question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_title: Option<String>,
    /// Accepts `"images": [..]` or the legacy `"image": ".."`. Multiple images are shown in a 2-column grid.
    #[serde(default, alias = "image", deserialize_with = "deserialize_images", skip_serializing_if = "Vec::is_empty")]
    images: Vec<PathBuf>,
    grade_range: GradeRange,
    type_spec: QuestionType,
    /// Answers to an open question that are graded with the max score automatically.
    /// Other answers still have to be graded manually.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    accepted_answers: Vec<String>,
}

/// Makes the comparison of open answers insensitive to case, accents, punctuation and whitespace.
fn normalize_answer(answer: &str) -> String {
    answer.to_lowercase()
        .chars()
        .map(|c| match c {
            'à'|'á'|'â'|'ã'|'ä'|'å' => 'a',
            'è'|'é'|'ê'|'ë' => 'e',
            'ì'|'í'|'î'|'ï' => 'i',
            'ò'|'ó'|'ô'|'õ'|'ö' => 'o',
            'ù'|'ú'|'û'|'ü' => 'u',
            'ý'|'ÿ' => 'y',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl Question {
    pub fn title(&self) -> &String {
        &self.title
    }

    pub fn display_title(&self) -> &String {
        self.display_title.as_ref().unwrap_or(&self.title)
    }

    pub fn images(&self) -> &Vec<PathBuf> {
        &self.images
    }

    pub fn grade_range(&self) -> GradeRange {
        self.grade_range
    }

    pub fn type_spec(&self) -> &QuestionType {
        &self.type_spec
    }

    pub fn accepted_answers(&self) -> &Vec<String> {
        &self.accepted_answers
    }
}

impl Question {
    pub fn max_score(&self) -> usize {
        self.grade_range.max
    }

    pub fn calculate_score(&self, answer: &AnswerType) -> Option<usize> {
        match (&self.type_spec, answer) {
            (QuestionType::MultiChoice{answer:correct_answer,..},AnswerType::MultiChoice(answer))
                => if answer == correct_answer { Some(self.max_score()) } else { Some(0) },
            (QuestionType::MultiOption{answers:correct_answers,..},AnswerType::MultiOption(answers))
                => if answers == correct_answers { Some(self.max_score()) } else { Some(0) },
            (QuestionType::Open,AnswerType::Open(answer)) => {
                let answer = normalize_answer(answer);
                self.accepted_answers.iter()
                    .any(|accepted| normalize_answer(accepted) == answer)
                    .then(|| self.max_score())
            },
            _ => None
        }
    }

    /// The correct answer as shown to the players, for open questions the first accepted answer.
    pub fn expected_answer(&self) -> Option<String> {
        match &self.type_spec {
            QuestionType::MultiChoice{options,answer} => Some(options[*answer].clone()),
            QuestionType::MultiOption{options,answers} => Some(stringify_answers(options,answers)),
            QuestionType::Open => self.accepted_answers.first().cloned(),
        }
    }

    pub fn get_answer_string(&self, answer: &AnswerType) -> String {
        match (&self.type_spec, answer) {
            (QuestionType::MultiChoice{options,..},AnswerType::MultiChoice(answer))
                => options[*answer].clone(),
            (QuestionType::MultiOption{options,..},AnswerType::MultiOption(answers))
                => stringify_answers(options,answers),
            (QuestionType::Open,AnswerType::Open(answer))
                => answer.clone(),
            _ => "".to_string()
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum QuestionType {
    MultiChoice {
        options: Vec<String>,
        answer: usize,
    },
    MultiOption {
        options: Vec<String>,
        answers: Vec<usize>,
    },
    Open
}

impl std::fmt::Display for QuestionType {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> Result<(), std::fmt::Error> {
        match self {
            QuestionType::MultiChoice { options, answer } 
				=> f.write_fmt(format_args!("MultiChoice\nexpected answer: {}", options[*answer])),
            QuestionType::MultiOption { options, answers } 
				=> f.write_fmt(format_args!("MultiOption\nexpected answer: {}", stringify_answers(options,answers))),
            QuestionType::Open => f.write_str("Open"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QuestionSendType {
    MultiChoice(Vec<String>),
    MultiOption(Vec<String>),
    Open
}

impl From<&QuestionType> for QuestionSendType {
    fn from(q: &QuestionType) -> Self {
        match q {
            QuestionType::MultiChoice{options,..} => QuestionSendType::MultiChoice(options.clone()),
            QuestionType::MultiOption{options,..} => QuestionSendType::MultiOption(options.clone()),
            QuestionType::Open => QuestionSendType::Open
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Answer {
    user: String,
    question: String,
    answer: AnswerType,
}

impl Answer {
    pub fn user(&self) -> &String {
        &self.user
    }

    pub fn question(&self) -> &String {
        &self.question
    }

    pub fn answer(&self) -> &AnswerType {
        &self.answer
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum AnswerType {
    MultiChoice(usize),
    MultiOption(Vec<usize>),
    Open(String)
}
#[cfg(test)]
mod tests {
    use super::*;

    fn parse(images: &str) -> Vec<PathBuf> {
        let json = format!(r#"{{"title":"q",{}"grade_range":{{"min":0,"max":1}},"type_spec":"Open"}}"#, images);
        serde_json::from_str::<Question>(&json).unwrap().images
    }

    #[test]
    fn images_accept_legacy_and_list_formats() {
        assert!(parse("").is_empty());
        assert!(parse(r#""image":null,"#).is_empty());
        assert_eq!(parse(r#""image":"a.png","#), vec![PathBuf::from("a.png")]);
        assert_eq!(parse(r#""images":["a.png","b.png"],"#), vec![PathBuf::from("a.png"), PathBuf::from("b.png")]);
    }

    #[test]
    fn accepted_answers_grade_open_questions() {
        let json = r#"{"title":"q","grade_range":{"min":0,"max":2},"type_spec":"Open","accepted_answers":["Juan Perón","Peron"]}"#;
        let question: Question = serde_json::from_str(json).unwrap();
        let score = |a: &str| question.calculate_score(&AnswerType::Open(a.into()));
        assert_eq!(score("juan peron"), Some(2));
        assert_eq!(score("  PERÓN! "), Some(2));
        assert_eq!(score("Evita"), None);

        let without: Question = serde_json::from_str(r#"{"title":"q","grade_range":{"min":0,"max":2},"type_spec":"Open"}"#).unwrap();
        assert_eq!(without.calculate_score(&AnswerType::Open("Peron".into())), None);
    }
}
