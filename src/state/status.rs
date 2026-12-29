use serde::{Deserialize, Serialize};

use super::question::{AnswerType, QuestionSendType};


#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Event {
    Lobby{
        users: Vec<String>
    },
    Question {
        title: String,
        display_title: String,
        id: usize,
        total: usize,
        images: Vec<String>,
        question_type: QuestionSendType,
        round: RoundProgress,
    },
    /// Intro slide shown before the first question of a round.
    RoundStart {
        id: usize,
        total: usize,
        title: String,
        description: Option<String>,
        question_count: usize,
    },
    /// Shown after the last question of a round, before the ranking is shared.
    RoundEnd {
        id: usize,
        total: usize,
        title: String,
    },
    Ranking(Ranking),
    /// The correct answers of a played round.
    RoundAnswers {
        id: usize,
        total: usize,
        title: Option<String>,
        answers: Vec<QuestionAnswer>,
    },
    Finished,
    Closed,
}

/// Position of a question within its round.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoundProgress {
    pub id: usize,
    pub total: usize,
    pub title: Option<String>,
    pub question_id: usize,
    pub question_total: usize,
    /// Players can go back to previous questions of the round to change their answer.
    #[serde(default)]
    pub revisit_questions: bool,
}

/// A question of a round together with its correct answer, if it has one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuestionAnswer {
    pub display_title: String,
    pub question_id: usize,
    pub answer: Option<String>,
}

/// A question of the current round as shown to a player, together with the answer of that player.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoundQuestion {
    pub title: String,
    pub display_title: String,
    pub images: Vec<String>,
    pub question_type: QuestionSendType,
    pub question_id: usize,
    pub answer: Option<AnswerType>,
}

impl Event {
    pub fn to_string(&self) -> String {
        serde_json::to_string(self).unwrap()
    }
} 

#[derive(Copy, Clone, Debug, Serialize, Deserialize)]
pub enum Score{
    Ungraded,
    Grade(usize)
}

impl Score {
    pub fn is_ungraded(&self) -> bool {
        match self {
            Score::Ungraded => true,
            _ => false
        }
    }
}

impl From<Option<usize>> for Score {
    fn from(opt: Option<usize>) -> Self {
        match opt {
            Some(s) => Score::Grade(s),
            None => Score::Ungraded
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ranking {
    pub max_score: usize,
    pub scores: Vec<(String,i32)>,
    /// True once all questions have been played, false for an intermediate standing.
    #[serde(default)]
    pub is_final: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum QuizStatus {
    Lobby,
    /// Intro of a round, before its first question.
    RoundStart{
        id:usize
    },
    /// End of a round, after its last question.
    RoundEnd{
        id:usize
    },
    Question{
        id:usize,
        locked:bool
    },
    Done
}

impl QuizStatus {
    pub fn is_lobby(&self) -> bool {
        if let QuizStatus::Lobby = self { true } else { false }
    }
    
    pub fn question(&self) -> Option<usize> {
        if let QuizStatus::Question{id,..} = self { Some(*id) } else { None }
    }

    pub fn _is_done(&self) -> bool {
        if let QuizStatus::Done = self { true } else { false }
    }
}