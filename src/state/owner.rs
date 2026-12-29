use std::{collections::HashMap, path::PathBuf};

use crate::error::{Error, QuizResult};

use super::{service::QuizStateJob, status::RoundProgress, Answer, AnswerType, Config, Event, Question, QuestionAnswer, QuestionType, QuizStatus, Ranking, RoundQuestion, Score};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc::Receiver;

fn image_urls(question: &Question) -> Vec<String> {
    question.images().iter().filter_map(|p| p.to_str().map(|s| s.to_string())).collect()
}

pub(super) fn create_quiz_state(root: PathBuf, config: Config, job_receiver: Receiver<QuizStateJob>) {            
    tokio::task::spawn(async move {
        let owner = QuizStateOwner{
            root,
            state: QuizState {
                config,
                status: QuizStatus::Lobby,
                users: HashMap::new(),
            }
        };

        owner.handle_jobs(job_receiver).await
    });
}

#[derive(Debug, Serialize, Deserialize)]
struct UserState {
    answers: HashMap<String,(AnswerType, Score)>,
    bonus_score: i32,
}

impl UserState {
    fn new() -> Self {
        UserState { answers: HashMap::new(), bonus_score: 0 }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct QuizState {
    config: Config,
    status: QuizStatus,
    users: HashMap<String, UserState>,
}

#[derive(Debug)]
struct QuizStateOwner {
    root: PathBuf,
    state: QuizState,
}

impl QuizStateOwner {
    async fn handle_jobs(mut self, mut job_receiver: Receiver<QuizStateJob>) {
        loop {
            if let Some(job) = job_receiver.recv().await {
                match job {
                    QuizStateJob::RootPath(sender)                                     => sender.send(self.root().clone()).unwrap(),
                    QuizStateJob::Title(sender)                                         => sender.send(self.title().into()).unwrap(),
                    QuizStateJob::Status(sender)                                    => sender.send(self.status().clone()).unwrap(),
                    QuizStateJob::UserCount(sender)                                      => sender.send(self.user_count()).unwrap(),
                    QuizStateJob::Users(sender)                                    => sender.send(self.users()).unwrap(),
                    QuizStateJob::UserExists(username, sender)                    => sender.send(self.user_exists(&username)).unwrap(),
                    QuizStateJob::RemoveUser(username, sender)       => sender.send(self.remove_user(username)).unwrap(),
                    QuizStateJob::AddUser(username, sender)          => sender.send(self.add_user(username)).unwrap(),
                    QuizStateJob::Lobby(sender)                                  => sender.send(self.lobby()).unwrap(),
                    QuizStateJob::Questions(sender)                => sender.send(self.questions()).unwrap(),
                    QuizStateJob::Question(index, sender)              => sender.send(self.question(index)).unwrap(),
                    QuizStateJob::Ranking(sender)                                      => sender.send(self.ranking()).unwrap(),
                    QuizStateJob::RoundAnswers(round, sender)    => sender.send(self.round_answers(round)).unwrap(),
                    QuizStateJob::UsersNoAnswer(sender)                            => sender.send(self.no_answer_users()).unwrap(),
                    QuizStateJob::UngradedAnswers(sender)                           => sender.send(self.ungraded_answers()).unwrap(),
                    QuizStateJob::Answers(index, sender)    => sender.send(self.answers(index)).unwrap(),
                    QuizStateJob::UpdateGrade(user, question_title, grade)       => self.update_grade(user, question_title, grade),
                    QuizStateJob::Start(sender)                                  => sender.send(self.start()).unwrap(),
                    QuizStateJob::Next(sender)                                   => sender.send(self.next()).unwrap(),
                    QuizStateJob::LockQuestion                                                          => self.lock_question(),
                    QuizStateJob::Redo(index, sender)                     => sender.send(self.redo(index)).unwrap(),
                    QuizStateJob::SubmitAnswer(answer, sender)  => sender.send(self.submit_answer(answer)).unwrap(),
                    QuizStateJob::RoundQuestions(username, sender) => sender.send(self.round_questions(&username)).unwrap(),
                    QuizStateJob::Bonus(username, bonus, sender)=> sender.send(self.add_bonus(username, bonus)).unwrap(),
                    QuizStateJob::Backup(path, sender)              => sender.send(self.backup(&path)).unwrap(),
                    QuizStateJob::ImportBackup(path, sender) => sender.send(self.import_backup(&path)).unwrap(),
                }
            }
        }
    }

    pub fn root(&self) -> &PathBuf {
        &self.root
    }

    pub fn title(&self) -> &str {
        &self.state.config.title()
    }
    
    pub fn status(&self) -> &QuizStatus {
        &self.state.status
    }

    pub fn user_count(&self) -> usize {
        self.state.users.len()
    }

    pub fn users(&self) -> Vec<(String, i32)> {
        self.state.users.iter().map(|(username, data)|{
                    (username.clone(), data.bonus_score)
                })
                .collect()
    }

    pub fn user_exists(&self, username: &String) -> bool {
        self.state.users.contains_key(username)
    }

    pub fn remove_user(&mut self, username: String) -> QuizResult<()> {
        if self.state.users.remove(&username).is_none() {
            return Err(Error::String(format!("User does not exist: `{}`", username)));
        }
        Ok(())
    }

    pub fn add_user(&mut self, username: String) -> QuizResult<()> {
        if !username.is_empty() && !self.user_exists(&username) {
            self.state.users.insert(username,UserState::new());
            Ok(())
        } else { Err(Error::Other) }
    }
    
    pub fn lobby(&self) -> Option<Event> {
        match self.status() {
            QuizStatus::Lobby => Some(Event::Lobby{users:self.state.users.keys().map(|s|s.clone()).collect()}),
            _ => None
        }
    }
    
    pub fn questions(&self) -> Vec<(Option<String>, Vec<(String,QuestionType)>)> {
        self.state.config.rounds().iter().map(|round|{
            (round.title().cloned(), round.questions().iter().map(|q|{
                (q.title().clone(),q.type_spec().clone())
            }).collect())
        }).collect()
    }

    fn question(&self, index: usize) -> Option<Question> {
        self.state.config.question_at(index).cloned()
    }
    
    pub fn ranking(&self) -> Ranking {
        let max_score = self.state.config.questions().fold(0,|acc,q| acc + q.max_score());
        let mut scores: Vec<_> = self.state.users.iter().map(|(user, user_state)|{
            let score = self.state.config.questions().fold(0,|acc, q| {
                match user_state.answers.get(q.title()) {
                    Some((_,Score::Grade(s))) => acc + s,
                    _ => acc
                }
            });
            (user.clone(), score as i32 + user_state.bonus_score)
        }).collect();
        scores.sort_by(|(_,a), (_,b)| b.cmp(a));
        let is_final = matches!(self.state.status, QuizStatus::Done);
        Ranking{max_score,scores,is_final}
    }

    pub fn no_answer_users(&self) -> Vec<String> {
        let cur_q = match self.status() {
            QuizStatus::Question{id,..} => *id,
            _ => return Vec::new()
        };
        if let Some(question) = self.state.config.question_at(cur_q) {
            self.state.users.iter().filter(|(_,user_state)|{
                user_state.answers.get(question.title()).is_none()
            })
            .map(|(u,_)| u.to_string())
            .collect()
        }
        else { Vec::new() }
    }

    /// Number of questions that have been shown so far.
    fn played_questions(&self) -> usize {
        match self.status() {
            QuizStatus::Lobby => 0,
            QuizStatus::RoundStart{id} => self.state.config.first_question_of_round(*id),
            QuizStatus::RoundEnd{id} => self.state.config.first_question_of_round(*id + 1),
            QuizStatus::Question{id,..} => *id + 1,
            QuizStatus::Done => self.state.config.question_count()
        }
    }

    /// The correct answers of the given round, or of the last round of which all questions have been shown.
    /// Only rounds of which all questions have been shown can be shared, the current question gets locked.
    pub fn round_answers(&mut self, round: Option<usize>) -> Result<Event, String> {
        let config = &self.state.config;
        let played = self.played_questions();
        let is_played = |r: usize| config.first_question_of_round(r + 1) <= played;
        let round_id = match round {
            Some(r) if r >= config.round_count() => return Err(format!("Round {} does not exist.", r + 1)),
            Some(r) if !is_played(r) => return Err(format!("Not all questions of round {} have been shown yet.", r + 1)),
            Some(r) => r,
            None => (0..config.round_count()).rev().find(|&r| is_played(r))
                .ok_or_else(|| "No round has been completed yet.".to_string())?,
        };
        let round = config.round(round_id).ok_or("Round does not exist.")?;
        let first = config.first_question_of_round(round_id);
        let event = Event::RoundAnswers {
            id: round_id,
            total: config.round_count(),
            title: round.title().cloned(),
            answers: round.questions().iter().enumerate().map(|(i,q)| QuestionAnswer {
                display_title: q.display_title().clone(),
                question_id: first + i,
                answer: q.expected_answer(),
            }).collect(),
        };
        // Players should not be able to change their answer once the answers are shown
        if self.status().question().and_then(|q| self.state.config.round_of_question(q)) == Some(round_id) {
            self.lock_question();
        }
        Ok(event)
    }

    pub fn ungraded_answers(&self) -> Vec<usize> {
        let played = self.played_questions();
        self.state.config.questions().take(played)
                .enumerate()
                .filter(|(_,q)|{
                    self.state.users.values().fold(false, |acc, user_state|{
                        acc | match user_state.answers.get(q.title()).map(|(_,s)|s.is_ungraded()) {
                            Some(u) => u,
                            None => false
                        }
                    })
                })
                .map(|(i,_)|i)
                .collect()
    }

    pub fn answers(&self, index: usize) 
        -> Option<(HashMap<String,(String,Score)>,std::ops::RangeInclusive<usize>)>
	{
        let question = self.state.config.question_at(index)?;
        Some((self.state.users.iter().map(|(user,user_state)|{
            if let Some((answer,score)) = user_state.answers.get(question.title()) 
                { (user.clone(),(question.get_answer_string(&answer),*score)) }
            else { (user.clone(),("".to_string(),Score::Ungraded)) }
        }).collect(),question.grade_range().range()))
    }

    pub fn update_grade(&mut self, user: String, question_title: String, grade: usize) {
        self.state.users.get_mut(&user)
            .and_then(|user_state| user_state.answers.get_mut(&question_title))
            .map(|(_,score)| *score = Score::Grade(grade));
    }

    fn question_event(&self, index: usize) -> Option<Event> {
        let question_count = self.state.config.question_count();
        if index == question_count {
            Some(Event::Finished)
        } else {
            let config = &self.state.config;
            let round_id = config.round_of_question(index)?;
            let round = config.round(round_id)?;
            self.question(index).map(|q|{
                Event::Question {
                    title: q.title().clone(), 
                    display_title: q.display_title().clone(),
                    id:index, total:question_count,
                    images: image_urls(&q),
                    question_type: q.type_spec().into(),
                    round: RoundProgress {
                        id: round_id,
                        total: config.round_count(),
                        title: round.title().cloned(),
                        question_id: index - config.first_question_of_round(round_id),
                        question_total: round.questions().len(),
                        revisit_questions: round.revisit_questions(),
                    },
                }
            })
        }
    }

    fn round_start_event(&self, index: usize) -> Option<Event> {
        let config = &self.state.config;
        let round = config.round(index)?;
        Some(Event::RoundStart {
            id: index,
            total: config.round_count(),
            title: round.title()?.clone(),
            description: round.description().cloned(),
            question_count: round.questions().len(),
        })
    }

    fn round_end_event(&self, index: usize) -> Option<Event> {
        let config = &self.state.config;
        let round = config.round(index)?;
        Some(Event::RoundEnd {
            id: index,
            total: config.round_count(),
            title: round.title()?.clone(),
        })
    }

    /// A round with a title gets an end slide after its last question, except the last round which ends with `Finished`.
    fn ending_round(&self, question: usize) -> Option<usize> {
        let config = &self.state.config;
        config.round_of_question(question).filter(|&r| {
            r + 1 < config.round_count()
                && config.first_question_of_round(r + 1) == question + 1
                && config.round(r).map_or(false, |r| r.has_intro())
        })
    }

    /// Moves to the question with the given id, or to the intro of its round when it is the first question of a round.
    /// Moving past the last question finishes the quiz.
    fn advance_to(&mut self, index: usize) -> Option<Event> {
        let config = &self.state.config;
        let intro_round = config.round_of_question(index).filter(|&r| {
            config.first_question_of_round(r) == index && config.round(r).map_or(false, |r| r.has_intro())
        });
        let (event, status) = if index == config.question_count() {
            (Some(Event::Finished), QuizStatus::Done)
        } else if let Some(round) = intro_round {
            (self.round_start_event(round), QuizStatus::RoundStart{id:round})
        } else {
            (self.question_event(index), QuizStatus::Question{id:index,locked:false})
        };
        if event.is_some() {
            self.state.status = status;
        }
        event
    }

    pub fn start(&mut self) -> Option<Event> {
        match &self.state.status {
            QuizStatus::Lobby => self.advance_to(0),
            _ => None
        }
    }
    
    pub fn next(&mut self) -> Option<Event> {
        let event = match self.state.status {
            QuizStatus::Question{id,..} => match self.ending_round(id) {
                Some(round) => self.round_end_event(round).map(|e|{
                    self.state.status = QuizStatus::RoundEnd{id:round};
                    e
                }),
                None => self.advance_to(id+1),
            },
            QuizStatus::RoundEnd{id} => self.advance_to(self.state.config.first_question_of_round(id+1)),
            QuizStatus::RoundStart{id} => {
                let index = self.state.config.first_question_of_round(id);
                self.question_event(index).map(|e|{
                    self.state.status = QuizStatus::Question{id:index,locked:false};
                    e
                })
            },
            _ => None
        };
        if event.is_some() {
            self.backup(&self.root.join(".backup_quiz")).unwrap();
        }
        event
    }
    
    pub fn lock_question(&mut self) {
        match &mut self.state.status {
            QuizStatus::Question{locked,..} => *locked = true,
            _ => ()
        }
    }
    
    pub fn redo(&mut self, index: usize) -> Option<Event> {
        if index >= self.state.config.question_count() {
            None
        } else {
            self.question_event(index).map(|e|{
                    match e {
                        Event::Question{..} => self.state.status = QuizStatus::Question{id:index,locked:false},
                        _ => ()
                    }
					e
                })
        }
    }

    pub fn submit_answer(&mut self, answer: Answer) -> Result<String,String> {
        let Some((index, question)) = self.state.config.question(answer.question()) else {
            return Err("Could not submit answer: server error.".into());
        };
        if !self.state.users.contains_key(answer.user()) {
            return Err("Could not submit answer: server error.".into());
        }
        self.can_answer(index)?;
        let answer_type = answer.answer().clone();
        let score = question.calculate_score(&answer_type).into();
        let answer_string = question.get_answer_string(&answer_type);
        if let Some(user_state) = self.state.users.get_mut(answer.user()) {
            user_state.answers.insert(answer.question().clone(), (answer_type, score));
        }
        Ok(answer_string)
    }

    /// The current question can be answered, and in a round with revisit_questions also the previous questions of that round.
    fn can_answer(&self, index: usize) -> Result<(), String> {
        match self.state.status {
            QuizStatus::Question{locked:true,..} => Err("Could not submit answer: question is locked.".into()),
            QuizStatus::Question{id,..} if id == index => Ok(()),
            _ => match self.revisitable_questions() {
                Some(questions) if questions.contains(&index) => Ok(()),
                _ => Err("Could not submit answer: no question open.".into()),
            }
        }
    }

    /// Ids of the questions played so far in the current round, if the round has revisit_questions.
    fn revisitable_questions(&self) -> Option<std::ops::RangeInclusive<usize>> {
        let QuizStatus::Question{id,..} = self.state.status else { return None };
        let config = &self.state.config;
        let round = config.round_of_question(id)?;
        config.round(round)?.revisit_questions()
            .then(|| config.first_question_of_round(round)..=id)
    }

    /// Questions played so far in the current round with the answers of the user, if the round has revisit_questions.
    pub fn round_questions(&self, username: &str) -> Vec<RoundQuestion> {
        let (Some(user_state), Some(questions)) = (self.state.users.get(username), self.revisitable_questions()) else {
            return Vec::new();
        };
        let first = *questions.start();
        questions.filter_map(|index| {
            let q = self.state.config.question_at(index)?;
            Some(RoundQuestion {
                title: q.title().clone(),
                display_title: q.display_title().clone(),
                images: image_urls(q),
                question_type: q.type_spec().into(),
                question_id: index - first,
                answer: user_state.answers.get(q.title()).map(|(answer,_)| answer.clone()),
            })
        }).collect()
    }
    
    pub fn add_bonus(&mut self, username: String, bonus: i32) -> QuizResult<()> {
        let Some(user_state) = self.state.users.get_mut(&username) else {
            return Err(Error::String(format!("User does not exist: `{}`", username)));
        };
        user_state.bonus_score += bonus;
        Ok(())
    }

    pub fn backup(&self, path: &PathBuf) -> QuizResult<()> {
        let state = serde_json::to_string(&self.state)?;
        Ok(std::fs::write(path, state)?)
    }

    pub fn import_backup(&mut self, path: &PathBuf) -> QuizResult<Option<Event>> {
        let data = std::fs::read_to_string(path)?;
        let state: QuizState = serde_json::from_str(&data)?;
        if self.state.users.keys().collect::<Vec<_>>() != state.users.keys().collect::<Vec<_>>() {
            return Err(Error::String("Current users and imported users do not match".into()));
        }
        self.state = state;
        Ok(match &self.state.status {
            QuizStatus::Question{id,..} => self.question_event(*id),
            QuizStatus::RoundStart{id} => self.round_start_event(*id),
            QuizStatus::RoundEnd{id} => self.round_end_event(*id),
            QuizStatus::Done => Some(Event::Finished),
            QuizStatus::Lobby => Some(Event::Lobby{users:self.state.users.keys().map(|s|s.clone()).collect()})
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner(config: &str) -> QuizStateOwner {
        static COUNT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("quiz_owner_test_{}_{}", std::process::id(), n));
        std::fs::create_dir_all(&root).unwrap();
        QuizStateOwner {
            root,
            state: QuizState { config: serde_json::from_str(config).unwrap(), status: QuizStatus::Lobby, users: HashMap::new() },
        }
    }

    fn q(title: &str) -> String {
        format!(r#"{{"title":"{}","grade_range":{{"min":0,"max":1}},"type_spec":"Open"}}"#, title)
    }

    fn step(event: Option<Event>) -> String {
        match event.unwrap() {
            Event::RoundStart{id, title, question_count, ..} => format!("round {} {} {}", id, title, question_count),
            Event::RoundEnd{id, title, ..} => format!("end of round {} {}", id, title),
            Event::Question{id, round, ..} => format!("question {} ({}.{})", id, round.id, round.question_id),
            Event::Finished => "finished".into(),
            e => panic!("unexpected event {:?}", e),
        }
    }

    #[test]
    fn rounds_have_an_intro_and_an_end() {
        let mut owner = owner(&format!(r#"{{"title":"quiz","rounds":[
            {{"title":"A","questions":[{},{}]}},
            {{"questions":[{}]}},
            {{"title":"C","questions":[{}]}}
        ]}}"#, q("a"), q("b"), q("c"), q("d")));
        assert_eq!(step(owner.start()), "round 0 A 2");
        assert_eq!(owner.ungraded_answers(), Vec::<usize>::new());
        assert_eq!(step(owner.next()), "question 0 (0.0)");
        assert_eq!(step(owner.next()), "question 1 (0.1)");
        assert_eq!(step(owner.next()), "end of round 0 A");
        assert!(matches!(owner.status(), QuizStatus::RoundEnd{id:0}));
        // Grading and sharing the ranking at the end of a round covers all questions of that round
        owner.add_user("u".into()).unwrap();
        for title in ["a", "b"] {
            owner.state.users.get_mut("u").unwrap().answers.insert(title.into(), (AnswerType::Open("x".into()), Score::Ungraded));
        }
        assert_eq!(owner.ungraded_answers(), vec![0, 1]);
        // A round without a title has no intro and no end
        assert_eq!(step(owner.next()), "question 2 (1.0)");
        assert_eq!(step(owner.next()), "round 2 C 1");
        assert!(matches!(owner.status(), QuizStatus::RoundStart{id:2}));
        assert_eq!(step(owner.next()), "question 3 (2.0)");
        // The last round ends with the quiz itself
        assert_eq!(step(owner.next()), "finished");
        assert!(owner.next().is_none());
        let _ = std::fs::remove_dir_all(owner.root());
    }

    fn answers(event: Result<Event, String>) -> (usize, Vec<Option<String>>) {
        match event.unwrap() {
            Event::RoundAnswers{id, answers, ..} => (id, answers.into_iter().map(|a| a.answer).collect()),
            e => panic!("unexpected event {:?}", e),
        }
    }

    #[test]
    fn answers_of_played_rounds_can_be_shared() {
        let open = r#"{"title":"o","grade_range":{"min":0,"max":1},"type_spec":"Open","accepted_answers":["Yes","Ja"]}"#;
        let choice = r#"{"title":"c","grade_range":{"min":0,"max":1},"type_spec":{"MultiChoice":{"options":["x","y"],"answer":1}}}"#;
        let options = r#"{"title":"m","grade_range":{"min":0,"max":1},"type_spec":{"MultiOption":{"options":["x","y","z"],"answers":[0,2]}}}"#;
        let mut owner = owner(&format!(r#"{{"title":"quiz","rounds":[
            {{"title":"A","questions":[{},{},{},{}]}},
            {{"questions":[{},{}]}}
        ]}}"#, open, choice, options, q("a"), q("b"), q("c")));
        assert!(owner.round_answers(None).is_err());
        owner.start();
        owner.next();
        assert!(owner.round_answers(None).is_err());
        assert!(owner.round_answers(Some(0)).is_err());
        owner.next(); owner.next(); owner.next(); owner.next();
        assert!(matches!(owner.status(), QuizStatus::RoundEnd{id:0}));
        let expected = vec![Some("Yes".into()), Some("y".into()), Some("x, z".into()), None];
        assert_eq!(answers(owner.round_answers(None)), (0, expected.clone()));
        assert!(owner.round_answers(Some(2)).is_err());

        // Sharing a previous round keeps the current question open, sharing during the last question of a round locks it
        owner.next();
        assert_eq!(answers(owner.round_answers(None)).0, 0);
        assert!(matches!(owner.status(), QuizStatus::Question{id:4,locked:false}));
        owner.next();
        assert_eq!(answers(owner.round_answers(None)), (1, vec![None, None]));
        assert!(matches!(owner.status(), QuizStatus::Question{id:5,locked:true}));
        assert_eq!(answers(owner.round_answers(Some(0))), (0, expected));
        assert_eq!(step(owner.next()), "finished");
        let _ = std::fs::remove_dir_all(owner.root());
    }

    fn answer(question: &str, text: &str) -> Answer {
        serde_json::from_str(&format!(r#"{{"user":"u","question":"{}","answer":{{"Open":"{}"}}}}"#, question, text)).unwrap()
    }

    #[test]
    fn answers_of_previous_questions_can_change_when_revisiting() {
        let mut owner = owner(&format!(r#"{{"title":"quiz","rounds":[
            {{"title":"A","revisit_questions":true,"questions":[{},{}]}},
            {{"title":"B","questions":[{},{}]}}
        ]}}"#, q("a"), q("b"), q("c"), q("d")));
        owner.add_user("u".into()).unwrap();
        owner.start();
        owner.next();
        assert!(owner.submit_answer(answer("a", "first")).is_ok());
        owner.next();
        assert!(owner.submit_answer(answer("a", "changed")).is_ok());
        assert!(owner.submit_answer(answer("c", "future")).is_err());
        let questions = owner.round_questions("u");
        assert_eq!(questions.iter().map(|q| q.question_id).collect::<Vec<_>>(), vec![0, 1]);
        assert!(matches!(&questions[0].answer, Some(AnswerType::Open(a)) if a == "changed"));
        assert!(questions[1].answer.is_none());
        assert!(owner.round_questions("unknown").is_empty());
        owner.lock_question();
        assert!(owner.submit_answer(answer("a", "locked")).is_err());

        // Once the round is over, its answers can no longer change
        assert_eq!(step(owner.next()), "end of round 0 A");
        assert!(owner.submit_answer(answer("a", "too late")).is_err());
        owner.next();
        owner.next();
        owner.next();
        assert!(matches!(owner.status(), QuizStatus::Question{id:3,..}));
        assert!(owner.submit_answer(answer("a", "too late")).is_err());
        assert!(owner.submit_answer(answer("c", "no revisiting")).is_err());
        assert!(owner.round_questions("u").is_empty());
        let _ = std::fs::remove_dir_all(owner.root());
    }
}
