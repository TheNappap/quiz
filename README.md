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
