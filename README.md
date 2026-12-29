# Quiz app

A small server backend writtin in async Rust for providing questions, answering and grading answers.

Features:
* Ability to load own quiz with multi-choice, multi-option and open questions.
* Questions are grouped in rounds. Each round with a `title` (and optional `description`) gets an intro slide before its first question and an end slide after its last question (except the last round, which ends with the quiz). At the end of a round, `grade` and `share` show the standings, `answers` shows the correct answers of the round (for open questions the first of the `accepted_answers`) and `next` continues with the next round. `start`/`next` go through these slides. Question ids used by the commands (`redo`, `grade`, `qsumm`) count over all rounds. A round without a `title` has no round slides, so a quiz without rounds is a single round without title.
  ```json
  {
      "title": "My quiz",
      "rounds": [
          {
              "title": "Pop culture",
              "description": "Music, series and games",
              "questions": [
                  { "title": "Who released the album Brat?", "grade_range": { "min": 0, "max": 1 }, "type_spec": "Open" }
              ]
          }
      ]
  }
  ```
* Questions can show one or more pictures with `"images": [...]` (multiple pictures are shown in a 2-column grid). The legacy `"image": "..."` is still accepted.
* A round with `"revisit_questions": true` lets players go back to the previous questions of that round and change their answers, until the round is over. Locking the current question also locks the previous ones. Changed answers are graded again (automatically, or they become ungraded for manual grading).
* Theoretically unlimited users (but probably not practical at a certain point)
* Automatic grading for all but open questions.
* Open questions can list `"accepted_answers": [...]`. A matching answer (ignoring case, accents, punctuation and extra spaces) gets the max grade automatically; other answers still have to be graded manually.
  ```json
  { "title": "Who released the album Brat?", "grade_range": { "min": 0, "max": 1 }, "type_spec": "Open", "accepted_answers": ["Charli XCX"] }
  ```
* Manual grading of questions.
* Locking questions to prevent accepting new answers.
* Redoing a question
* Creating and importing backups
* Including a simple sample frontend.
* Including presentation slides (`quiz/slides/`) for a big screen/projector: open `http://<server>/slides/` and the slides follow the quiz live (lobby with join url and players, questions with images and options, answers of a round, intermediate and final rankings). Copy the `slides` folder into your quiz root together with the frontend. Press `F` for fullscreen.
  * The `slides [JOIN]` command opens the slides in the default browser. `JOIN` is the address shown to players for joining (e.g. a domain name that points to the server), by default the address of the server. The same can be done with `http://<server>/slides/?join=<address>`.
