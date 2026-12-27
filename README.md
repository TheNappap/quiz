# Quiz app

A small server backend writtin in async Rust for providing questions, answering and grading answers.

Features:
* Ability to load own quiz with multi-choice, multi-option and open questions.
* Questions can show one or more pictures with `"images": [...]` (multiple pictures are shown in a 2-column grid). The legacy `"image": "..."` is still accepted.
* Theoretically unlimited users (but probably not practical at a certain point)
* Automatic grading for all but open questions.
* Manual grading of questions.
* Locking questions to prevent accepting new answers.
* Redoing a question
* Creating and importing backups
* Including a simple sample frontend.
* Including presentation slides (`quiz/slides/`) for a big screen/projector: open `http://<server>/slides/` and the slides follow the quiz live (lobby with join url and players, questions with images and options, intermediate and final rankings). Copy the `slides` folder into your quiz root together with the frontend. Press `F` for fullscreen.
  * The `slides [JOIN]` command opens the slides in the default browser. `JOIN` is the address shown to players for joining (e.g. a domain name that points to the server), by default the address of the server. The same can be done with `http://<server>/slides/?join=<address>`.
