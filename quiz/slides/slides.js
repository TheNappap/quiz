const OPTION_LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
// Address shown to players for joining, e.g. "myquiz.com".
// Can also be set per screen with ?join=... in the slides url. Empty: the address of this server.
const DEFAULT_JOIN_URL = "";
const JOIN_URL = new URLSearchParams(window.location.search).get("join") || DEFAULT_JOIN_URL || window.location.origin + "/";

let quizTitle = "";
let lastQuestion = null;
let lastRoundEnd = null;
let eventSource;

function el(tag, className, text) {
	const e = document.createElement(tag);
	if (className) e.className = className;
	if (text !== undefined) e.textContent = text;
	return e;
}

function slide() {
	return document.getElementById("slide");
}

function setSlide(className, ...children) {
	const s = slide();
	s.className = className;
	s.replaceChildren(...children);
	// Restart the entry animation on every new slide
	void s.offsetWidth;
	s.classList.add("enter");
}

function setHeader(qNr, progress) {
	document.getElementById("q_nr").textContent = qNr || "";
	const bar = document.getElementById("progress_bar");
	bar.style.width = progress === undefined ? "0" : (progress * 100) + "%";
	document.getElementById("progress").classList.toggle("hidden", progress === undefined);
}

function setFooterJoin(visible) {
	document.getElementById("join").textContent = visible ? "Join at " + JOIN_URL : "";
}

function imageSrc(src) {
	// Image paths in the config are relative to the quiz root, the slides live in a subfolder
	return new URL(src.replace(/\\/g, "/"), window.location.origin + "/").href;
}

function loadTitle() {
	fetch("/title")
		.then(r => r.ok ? r.text() : "")
		.then(title => {
			quizTitle = title;
			document.getElementById("quiz_title").textContent = title;
			document.title = title ? title + " - slides" : "Quiz slides";
			if (slide().classList.contains("waiting")) onWaiting();
		})
		.catch(() => {});
}

function fetchLatestEvent() {
	fetch("/last_event", { cache: "no-store" })
		.then(r => r.ok ? r.text() : "null")
		.then(text => handleEvent(JSON.parse(text)))
		.catch(err => console.log("Could not fetch last event", err));
}

function setConnected(connected) {
	const c = document.getElementById("connection");
	c.classList.toggle("online", connected);
	c.classList.toggle("offline", !connected);
}

function createEventSource() {
	eventSource = new EventSource("/sse");
	eventSource.onopen = () => {
		setConnected(true);
		// Catch up on anything missed while (re)connecting
		fetchLatestEvent();
	};
	eventSource.onmessage = ev => handleEvent(JSON.parse(ev.data));
	eventSource.onerror = () => setConnected(false);
}

function handleEvent(data) {
	if (data === null) {
		onWaiting();
	} else if (data.Lobby) {
		onLobby(data.Lobby);
	} else if (data.Question) {
		onQuestion(data.Question);
	} else if (data.RoundStart) {
		onRoundStart(data.RoundStart);
	} else if (data.RoundEnd) {
		onRoundEnd(data.RoundEnd);
	} else if (data.Ranking) {
		onRanking(data.Ranking);
	} else if (data.RoundAnswers) {
		onRoundAnswers(data.RoundAnswers);
	} else if (data === "Finished") {
		onFinished();
	} else if (data === "Closed") {
		onClosed();
	} else {
		console.log("Unknown event: " + JSON.stringify(data));
	}
}

function joinBlock() {
	const block = el("div", "join_block");
	block.append(el("div", "join_label", "Grab your phone and go to"), el("div", "join_url", JOIN_URL));
	return block;
}

function onWaiting() {
	setHeader();
	setFooterJoin(false);
	setSlide("waiting center",
		el("h1", "big_title", quizTitle || "Quiz"),
		joinBlock(),
		el("p", "subtle", "Waiting for players..."));
}

function onLobby(lobby) {
	setHeader();
	setFooterJoin(false);
	const users = lobby.users || [];
	const players = el("div", "players");
	for (const user of users) {
		players.append(el("div", "player", user));
	}
	const count = users.length === 1 ? "1 player joined" : users.length + " players joined";
	setSlide("lobby center",
		el("h1", "big_title", quizTitle || "Quiz"),
		joinBlock(),
		el("h2", "count", count),
		players,
		el("p", "subtle", "The quiz will start soon..."));
}

function questionHint(type) {
	if (type.MultiChoice) return "Choose one answer";
	if (type.MultiOption) return "Choose all correct answers";
	if (type === "Open") return "Type your answer";
	return "";
}

function onRoundStart(round) {
	setHeader("Round " + (round.id + 1) + " / " + round.total);
	setFooterJoin(true);
	const children = [
		el("div", "question_label", "Round " + (round.id + 1) + " of " + round.total),
		el("h1", "big_title", round.title),
	];
	if (round.description) children.push(el("p", "subtle", round.description));
	children.push(el("div", "hint_badge", round.question_count + (round.question_count === 1 ? " question" : " questions")));
	setSlide("round_start center", ...children);
}

function onRoundEnd(round) {
	lastRoundEnd = round;
	setHeader("Round " + (round.id + 1) + " / " + round.total);
	setFooterJoin(false);
	setSlide("round_end center",
		el("div", "question_label", "End of round " + (round.id + 1)),
		el("h1", "big_title", round.title),
		el("p", "subtle", "Take a breather... the next round starts soon!"));
}

function hasRoundTitle(question) {
	return question.round && question.round.title;
}

function onQuestion(question) {
	lastQuestion = question;
	lastRoundEnd = null;
	const nr = question.id + 1;
	const round = question.round;
	setHeader(hasRoundTitle(question)
		? "Round " + (round.id + 1) + " · Question " + (round.question_id + 1) + " / " + round.question_total
		: "Question " + nr + " / " + question.total,
		nr / question.total);
	setFooterJoin(true);

	const children = [];
	const head = el("div", "question_head");
	head.append(el("div", "question_label", hasRoundTitle(question) ? round.title + " · Question " + (round.question_id + 1) : "Question " + nr));
	head.append(el("h1", "question_title", question.display_title || question.title));
	const hint = questionHint(question.question_type);
	if (hint) head.append(el("div", "hint_badge", hint));
	children.push(head);

	const body = el("div", "question_body");
	const images = question.images || [];
	if (images.length) {
		const imageDiv = el("div", "images" + (images.length > 1 ? " grid" : ""));
		for (const src of images) {
			const img = el("img");
			img.src = imageSrc(src);
			img.alt = "";
			imageDiv.append(img);
		}
		body.append(imageDiv);
	}

	const options = question.question_type.MultiChoice || question.question_type.MultiOption;
	if (options) {
		const list = el("div", "options" + (options.length > 4 ? " many" : ""));
		options.forEach((option, index) => {
			const o = el("div", "option option_" + (index % 6));
			o.append(el("span", "letter", OPTION_LETTERS[index] || String(index + 1)), el("span", "option_text", option));
			list.append(o);
		});
		body.append(list);
	}
	if (body.childElementCount) children.push(body);

	setSlide("question" + (images.length ? " has_images" : " center"), ...children);
}

function onRanking(ranking) {
	setHeader();
	setFooterJoin(false);
	const scores = ranking.scores || [];
	const max = Math.max(ranking.max_score, 1);

	// Equal scores share the same position
	const positions = [];
	scores.forEach(([, score], i) => {
		positions.push(i > 0 && score === scores[i - 1][1] ? positions[i - 1] : i + 1);
	});

	const children = [el("h1", "ranking_title", ranking.is_final ? "Final ranking" : "Intermediate ranking")];
	if (!ranking.is_final) {
		const q = lastQuestion;
		const roundDone = lastRoundEnd || (q && hasRoundTitle(q) && q.round.question_id + 1 === q.round.question_total ? q.round : null);
		const after = roundDone ? "Standing after round " + (roundDone.id + 1) + ": " + roundDone.title + " · "
			: q ? "Standing after question " + (q.id + 1) + " / " + q.total + " · "
			: "";
		children.push(el("p", "subtle", after + "Maximum score: " + ranking.max_score));
	}

	if (ranking.is_final && scores.length) {
		const podium = el("div", "podium");
		// Visual order: 2nd, 1st, 3rd
		for (const i of [1, 0, 2]) {
			if (i >= scores.length) continue;
			const step = el("div", "step place_" + Math.min(positions[i], 3));
			step.append(
				el("div", "podium_name", scores[i][0]),
				el("div", "podium_score", scores[i][1] + " / " + ranking.max_score),
				el("div", "podium_block", String(positions[i])));
			podium.append(step);
		}
		children.push(podium);
	}

	const rest = ranking.is_final ? scores.map((s, i) => [s, i]).slice(3) : scores.map((s, i) => [s, i]);
	if (rest.length) {
		const list = el("div", "ranking_list" + (rest.length > 10 ? " columns" : ""));
		rest.forEach(([[name, score], i], row) => {
			const r = el("div", "rank_row" + (positions[i] <= 3 ? " top" : ""));
			r.style.animationDelay = (row * 0.08) + "s";
			const bar = el("div", "rank_bar");
			bar.style.width = Math.max(0, Math.min(1, score / max)) * 100 + "%";
			r.append(
				el("span", "rank_pos", positions[i] + "."),
				el("span", "rank_name", name),
				el("span", "rank_score", score + " / " + ranking.max_score),
				bar);
			list.append(r);
		});
		children.push(list);
	}

	if (!scores.length) children.push(el("p", "subtle", "No players"));
	setSlide("ranking" + (ranking.is_final ? " final" : ""), ...children);
}

function onRoundAnswers(round) {
	setHeader("Round " + (round.id + 1) + " / " + round.total);
	setFooterJoin(false);
	const answers = round.answers || [];
	const list = el("div", "answers_list" + (answers.length > 8 ? " columns" : ""));
	answers.forEach((answer, row) => {
		const r = el("div", "answer_row");
		r.style.animationDelay = (row * 0.08) + "s";
		const text = el("div", "answer_text" + (answer.answer ? "" : " missing"), answer.answer || "No fixed answer");
		const q = el("div", "answer_question");
		q.append(el("span", "answer_nr", (row + 1) + "."), el("span", "", answer.display_title));
		r.append(q, text);
		list.append(r);
	});
	setSlide("round_answers",
		el("div", "question_label", round.title ? "Round " + (round.id + 1) + " · " + round.title : "Round " + (round.id + 1)),
		el("h1", "ranking_title", "Answers"),
		list);
}

function onFinished() {
	setHeader();
	setFooterJoin(false);
	setSlide("finished center",
		el("h1", "big_title", "That was the last question!"),
		el("p", "subtle", "The answers are being graded, the ranking follows soon..."));
}

function onClosed() {
	setHeader();
	setFooterJoin(false);
	setSlide("closed center",
		el("h1", "big_title", "Thanks for playing!"),
		el("p", "subtle", quizTitle));
	if (eventSource) eventSource.close();
	setConnected(false);
}

function toggleFullscreen() {
	if (document.fullscreenElement) {
		document.exitFullscreen();
	} else {
		document.documentElement.requestFullscreen().catch(() => {});
	}
}

window.onload = () => {
	if (location.protocol === "file:") return;
	onWaiting();
	loadTitle();
	createEventSource();
	document.addEventListener("keydown", ev => {
		if (ev.key === "f" || ev.key === "F") toggleFullscreen();
	});
	document.addEventListener("dblclick", toggleFullscreen);
};
