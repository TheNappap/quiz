use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use tabular::{Row, Table};
use tokio::io::{self, AsyncBufReadExt, BufReader};

use crate::{server::SseService, state::{Event, QuizStateService, QuizStatus, Ranking, Score}};

async fn yes_no_question(message: &str) -> bool {
    loop {
        use std::io::Write;
        print!("{} (y/n)> ", message);
        std::io::stdout().flush().expect("Output flush failed");
        let mut s = String::new();
        BufReader::new(io::stdin()).read_line(&mut s).await.expect("Did not enter a correct string");
        match s.trim() {
            "y" => return true,
            "n" => return false,
            _   => println!("Answer y or n"),
        }
    }
}

fn unquote(string: &mut String) {
    *string = string.trim_matches(['"','`','\'']).to_owned();
}

pub async fn status(state: QuizStateService) {
    print!("status: ");
    let status = state.status().await;
    match status {
        QuizStatus::Lobby => println!("In Lobby"),
        QuizStatus::Done => println!("Finished Quiz"),
        QuizStatus::RoundStart{id} | QuizStatus::RoundEnd{id} => {
            let rounds = state.questions().await;
            let title = rounds.get(id).and_then(|(title,_)| title.clone()).unwrap_or_default();
            let phase = if let QuizStatus::RoundStart{..} = status { "Start of round" } else { "End of round" };
            println!("{}\nround: {}/{}\ntitle: {}", phase, id+1, rounds.len(), title);
        }
        QuizStatus::Question{id,locked} => {
            let question = state.question(id).await.unwrap();
            println!("Question in progress\nid: {}\nquestion: {}", id, &question.title());
            if locked {
                println!("LOCKED");
            }
        }
    }
}

pub async fn questions(state: QuizStateService) {
    let mut table = Table::new("\t{:<}: {:<} {:<}");
    let rounds = state.questions().await;
    let round_count = rounds.len();
    let mut i = 0;
    for (r,(round_title,questions)) in rounds.into_iter().enumerate() {
        if round_count > 1 || round_title.is_some() {
            table.add_heading(format!("Round {}/{}: {}", r+1, round_count, round_title.unwrap_or_default()));
        }
        for (title,type_) in questions {
            table.add_row(Row::new()
                .with_cell(i)
                .with_cell(title)
                .with_cell(type_));
            i += 1;
        }
    }
    println!("{}", table);
}

pub async fn users(state: QuizStateService) {
    let mut table = Table::new("\t{:<} {:>}");
    table.add_row(Row::new().with_cell("Users").with_cell("Bonus"));
    for (user, bonus) in state.users().await {
        table.add_row(Row::new().with_cell(format!("`{}`", user)).with_cell(bonus));
    }
    println!("{}", table);
}

pub async fn remove_user(state: QuizStateService, mut user: String) {
    unquote(&mut user);
    match state.remove_user(&user).await {
        Ok(_) => println!("Succesfully removed user: {}", user),
        Err(e) => println!("An error occurred while trying to remove user: {}", e),
    }
}

pub async fn start_event(state: QuizStateService, sse: SseService) {
    if state.user_count().await == 0 {
        println!("No users logged in yet.");
        return;
    }
    if !state.status().await.is_lobby() { return }

    users(state.clone()).await;
    if !yes_no_question("Do you want to start the quiz?").await {
        return;
    }

    let start = state.start().await;
    if let Some(e) = start {
        status(state.clone()).await;
        sse.send_event(e).await;
    }
}

pub async fn continue_on_all_answered(state: QuizStateService) -> bool {
    let no_answer_users = state.no_answer_users().await;
    if no_answer_users.is_empty() {
        true
    } else {
        if state.status().await.question().is_some() {
            let mut table = Table::new("\t{:<}");
            table.add_heading("Not all users have answered yet:");
            for user in no_answer_users {
                table.add_row(Row::new().with_cell(user));
            }
            println!("{}", table);
            if yes_no_question("Do you want to continue anyway?").await {
                return true;
            }
        }
        false
    }
}

pub async fn next(state: QuizStateService, sse: SseService) {
    if !continue_on_all_answered(state.clone()).await {
        return
    }

    let next = state.next().await;
    if let Some(e) = next {
        if let Event::RoundEnd{..} = e {
            println!("End of round: use `grade` and `share` to show the standings, `answers` to show the correct answers, `next` continues with the next round.");
        }
        sse.send_event(e).await;
    }
}

pub async fn lock_question(state: QuizStateService) {
    if !continue_on_all_answered(state.clone()).await {
        return
    }
    state.lock_question().await;
}

pub async fn redo_question(state: QuizStateService, sse: SseService, id: Option<usize>) {
    let index = match id {
        Some(index) => index,
        None => if let QuizStatus::Question{id,..} = state.status().await { id } 
                else { return }
    };
    let redo_event = state.redo(index).await;
    if let Some(e) = redo_event {
        sse.send_event(e).await;
    }
}

pub async fn share_ranking(state: QuizStateService, sse: SseService) {
    if state.status().await.is_lobby() { return }
    if !continue_on_all_answered(state.clone()).await {
        return
    }

    let ungraded_answers = state.ungraded_answers().await;
    if ungraded_answers.is_empty() {
        ranking(state.clone()).await;
        let ranking = state.ranking().await;
        sse.send_event(Event::Ranking(ranking)).await;
    } else {
        println!("There are ungraded answers left.\nUngraded questions:{:?}",ungraded_answers);
    }
}

pub async fn share_answers(state: QuizStateService, sse: SseService, round: Option<usize>) {
    if round == Some(0) {
        println!("Round numbers start at 1.");
        return;
    }
    if !continue_on_all_answered(state.clone()).await {
        return
    }

    match state.round_answers(round.map(|r| r - 1)).await {
        Ok(event) => {
            if let Event::RoundAnswers{id, total, title, answers} = &event {
                let mut table = Table::new("\t{:<}: {:<}\t{:<}")
                    .with_heading(format!("Answers of round {}/{}: {}", id+1, total, title.clone().unwrap_or_default()));
                for answer in answers {
                    table.add_row(Row::new()
                        .with_cell(answer.question_id)
                        .with_cell(&answer.display_title)
                        .with_cell(answer.answer.as_deref().unwrap_or("-")));
                }
                println!("{}", table);
            }
            sse.send_event(event).await;
            println!("Use `next` to continue.");
        },
        Err(e) => println!("{}", e),
    }
}

pub async fn ranking(state: QuizStateService) {
    let Ranking{max_score,scores,is_final} = state.ranking().await;
    println!("{}", if is_final { "Final ranking:" } else { "Intermediate ranking:" });
    let mut table = Table::new("\t{:<}: {:>}/{:<}");
    for (user,score) in scores {
        table.add_row(Row::new()
            .with_cell(user)
            .with_cell(score)
            .with_cell(max_score));
    }
    println!("{}", table);
}

pub async fn grade(state: QuizStateService, id: Option<usize>) {
    match id {
        Some(id) => qsumm(state, Some(id), true).await,
        None => {
            for i in state.ungraded_answers().await {
                if !yes_no_question(&format!("Next question: {}! Do you want to continue grading?", i)).await {
                    return;
                }
                qsumm(state.clone(), Some(i), true).await
            }
            println!("All answers are graded.");
        }
    }
}

pub async fn qsumm(state: QuizStateService, id: Option<usize>, do_grade: bool) {
    assert!(!do_grade || !id.is_none());

    let index = match id {
        Some(index) => index,
        None => if let Some(index) = state.status().await.question() { index } 
                else { return }
    };

    let question = state.question(index).await;
    let answers = state.answers(index).await;
    if let (Some(question),Some((answers,score_range))) = (question, answers) {
        let title = question.title();
        let type_ = question.type_spec();
        let mut table_head = Table::new("\t{:<}\t{:^} {:>}")
            .with_heading(format!("question: {}", title))
            .with_heading(format!("type: {}", type_));
        if !question.accepted_answers().is_empty() {
            table_head.add_heading(format!("accepted answers: {}", question.accepted_answers().join(", ")));
        }
        let table_head = table_head
            .with_row(Row::new().with_cell("")
                .with_cell("Answer")
                .with_cell("Grade"));
        let mut table = table_head.clone();
        for (user, (answer,score)) in answers {
            let row_head = Row::new()
                    .with_cell(user.clone())
                    .with_cell(answer.clone().replace("\n"," "));
            let mut row = row_head.clone().with_cell(match score {
                        Score::Grade(s) => format!("{}/{}",s,score_range.end()),
                        Score::Ungraded => "not graded yet".to_string(),
                    });
            if do_grade {
                println!("{}", table_head.clone().with_row(row.clone()));
                if let Some(new_grade) = grade_answer(state.clone(), &user, &title, score_range.clone()).await {
                    row = row_head.with_cell(format!("{}/{}",new_grade,score_range.end()))
                }
            }
            table.add_row(row);
        }
        println!("{}", table);
    }
}

async fn grade_answer(state: QuizStateService,user: &String, question: &String, range: std::ops::RangeInclusive<usize>) -> Option<usize> {
    loop {
        use std::io::Write;
        print!("Grade (range: {},...,{} or `skip`)> ",range.start(),range.end());
        std::io::stdout().flush().expect("Output flush failed");
        let mut s = String::new();
        BufReader::new(io::stdin()).read_line(&mut s).await.expect("Did not enter a correct string");
        let s = s.trim();
        if s == "skip" {
            return None;
        }

        let result = s.parse::<usize>()
            .map_err(|e| e.to_string())
            .and_then(|s|{
                if range.contains(&s) { Ok(s) }
                else { Err("Score not in range.".to_string()) }
            });
        match result {
            Ok(s) => {
                state.update_grade(user, question, s).await;
                return Some(s);
            },
            Err(e) => println!("{}",e),
        }
    }
}

pub async fn add_bonus(state: QuizStateService, mut user: String, bonus: i32) {
    unquote(&mut user);
    match state.add_bonus(&user, bonus).await {
        Ok(_) => println!("Bonus was added successfully"),
        Err(e) => println!("An error occurred while trying to add bonus: {}", e),
    }
}

pub async fn backup(state: QuizStateService, file: String) {
    let path = file.into();
    match state.backup(&path).await {
        Ok(_) => println!("Backup created: {:?}", path),
        Err(e) => println!("An error occurred while trying to backup: {}", e),
    }
}

pub async fn import_backup(state: QuizStateService, sse: SseService, file: String) {
    let path = file.into();
    match state.import_backup(&path).await {
        Ok(ev) => { 
            println!("Succesfully imported: {:?}", path);
            if let Some(ev) = ev {
                sse.send_event(ev).await;
            }
        },
        Err(e) => println!("An error occurred while trying to import backup: {}", e),
    }
}

fn slides_url(socket: SocketAddr, join: Option<&str>) -> String {
    let mut socket = socket;
    if socket.ip().is_unspecified() {
        socket.set_ip(Ipv4Addr::LOCALHOST.into());
    }
    let host = if socket.port() == 80 {
        match socket.ip() {
            IpAddr::V4(ip) => ip.to_string(),
            IpAddr::V6(ip) => format!("[{}]", ip),
        }
    } else {
        socket.to_string()
    };
    let mut url = format!("http://{}/slides/", host);
    if let Some(join) = join {
        url.push_str("?join=");
        for byte in join.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => url.push(byte as char),
                _ => url.push_str(&format!("%{:02X}", byte)),
            }
        }
    }
    url
}

fn open_in_browser(url: &str) -> std::io::Result<std::process::Child> {
    use std::process::Command;
    // rundll32 avoids cmd.exe interpreting characters like % in the url
    #[cfg(target_os = "windows")]
    return Command::new("rundll32").args(["url.dll,FileProtocolHandler", url]).spawn();
    #[cfg(target_os = "macos")]
    return Command::new("open").arg(url).spawn();
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    return Command::new("xdg-open").arg(url).spawn();
}

pub fn open_slides(socket: SocketAddr, join: Option<String>) {
    let join = join.map(|mut join| { unquote(&mut join); join });
    let url = slides_url(socket, join.as_deref());
    match open_in_browser(&url) {
        Ok(_) => println!("Opened slides: {}", url),
        Err(e) => println!("Could not open a browser ({}), open the slides manually: {}", e, url),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slides_url_with_and_without_join() {
        let socket: SocketAddr = "192.168.1.5:80".parse().unwrap();
        assert_eq!(slides_url(socket, None), "http://192.168.1.5/slides/");
        assert_eq!(slides_url(socket, Some("oudejaarsquiz.be")), "http://192.168.1.5/slides/?join=oudejaarsquiz.be");
        assert_eq!(slides_url(socket, Some("https://quiz.be/?a=1&b")), "http://192.168.1.5/slides/?join=https%3A%2F%2Fquiz.be%2F%3Fa%3D1%26b");
        assert_eq!(slides_url("0.0.0.0:8080".parse().unwrap(), None), "http://127.0.0.1:8080/slides/");
        assert_eq!(slides_url("[::1]:80".parse().unwrap(), None), "http://[::1]/slides/");
    }
}