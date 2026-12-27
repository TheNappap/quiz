
import { onError,onInfo } from "./utils.js"

var eventSource;

export function createEventSource() {
	eventSource = new EventSource('/sse');
	eventSource.onmessage = onEventMessage;
	eventSource.onerror = onEventError;
	window.onbeforeunload = function(){
		eventSource.onerror = function(){}
	}
	fetchLatestEvent();
}

export function fetchLatestEvent() {
	var username = window.localStorage.getItem('Quiz_username');
	if (username == null) {
		return
	}
	var xmlHttp = new XMLHttpRequest();
    xmlHttp.onreadystatechange = function() {
        if (xmlHttp.readyState == 4) {
			if (xmlHttp.status == 200) {
				var ev = { data: xmlHttp.responseText};
				onEventMessage(ev);
			} else {
				onError(xmlHttp.responseText);
			}
		}
    }
    xmlHttp.open("POST", "/last_event");
    xmlHttp.send(username);
}

function onEventError(ev) {
	console.log("SSE Error:");
	console.log(ev);
}

function onEventMessage(ev) {
	onError("");
	onInfo("");

	document.getElementById("image").innerHTML = "";

	var data = JSON.parse(ev.data);
	console.log("Received event: " + JSON.stringify(data));
	if (data.Lobby) {
		onLobby(data.Lobby);
	} else if (data.Question) {
		onQuestion(data.Question);
	} else if (data.RoundStart) {
		onRoundStart(data.RoundStart);
	} else if (data.RoundEnd) {
		onRoundEnd(data.RoundEnd);
	} else if (data.Ranking) {
		onRanking(data.Ranking);
	} else if (data == "Finished") {
		onFinished();
	} else if (data == "Closed") {
		onClosed();
	} else {
		console.log("Unknown event: " + ev.data);
	}
}

function onLobby(lobby) {
	document.getElementById("sub_title").innerHTML = "Waiting for quiz to start...";
	document.getElementById("main_frame").innerHTML = "";
	var table = document.createElement('table');
	var tr = document.createElement('tr');
	tr.innerHTML = "<tr><th>Users</th></tr>";
	table.appendChild(tr);
	for (var user of lobby.users) {
		var tr = document.createElement('tr');
		var td = document.createElement('td');
		td.innerHTML = user;
		tr.appendChild(td);
		table.appendChild(tr);
	}
	document.getElementById("main_frame").appendChild(table);
}

function onRoundStart(round) {
	document.getElementById("sub_title").textContent = "Round " + (round.id+1) + "/" + round.total + ": " + round.title;
	document.getElementById("q_nr").innerHTML = "";
	var frame = document.getElementById("main_frame");
	frame.innerHTML = "";
	if (round.description) {
		var p = document.createElement("p");
		p.textContent = round.description;
		frame.appendChild(p);
	}
	var count = document.createElement("p");
	count.textContent = round.question_count + (round.question_count == 1 ? " question" : " questions");
	frame.appendChild(count);
}

function onRoundEnd(round) {
	document.getElementById("sub_title").textContent = "End of round " + (round.id+1) + ": " + round.title;
	document.getElementById("q_nr").innerHTML = "";
	document.getElementById("main_frame").innerHTML = "";
	var p = document.createElement("p");
	p.textContent = "Take a breather... the next round starts soon!";
	document.getElementById("main_frame").appendChild(p);
}

function onQuestion(question) {
	document.getElementById("main_frame").innerHTML = "";
	document.getElementById("sub_title").innerHTML = question.display_title || question.title;
	var round = question.round;
	document.getElementById("q_nr").innerHTML = round && round.title
		? "Round " + (round.id+1) + " - " + (round.question_id+1) + "/" + round.question_total
		: (question.id+1) + "/" + question.total;
	var images = question.images || [];
	var imageDiv = document.getElementById("image");
	imageDiv.classList.toggle("grid", images.length > 1);
	for (var src of images) {
		var img = document.createElement("img");
		img.src = src;
		imageDiv.appendChild(img);
	}
	if (question.question_type.MultiChoice) {
		onMultiChoice(question.title, question.question_type.MultiChoice);
	} else if (question.question_type.MultiOption) {
		onMultiOption(question.title, question.question_type.MultiOption);
	} else if (question.question_type == "Open") {
		onOpen(question.title);
	} else {
		console.log("Unknown question: ");
		console.log(question);
		document.getElementById("sub_title").innerHTML = "Received unknown question type.";
		return;
	}
}

function onMultiChoice(title, multichoice) {
	for (const [index,option] of multichoice.entries()) {
		var input = document.createElement("input");
		input.type = "radio";
		input.id = option;
		input.name = "question";
		input.value = index;
		document.getElementById("main_frame").appendChild(input);
		document.getElementById("main_frame").innerHTML += " " + option + "</br>" + "</br>";
	}
	var submit = document.createElement("button");
	submit.innerHTML = "Submit";
	submit.onclick = function() {
		for (var input of document.getElementsByName("question")) {
			if (input.checked) {
				submitAnswer(title, { "MultiChoice": Number(input.value) });
				return;
			}
		}
	}
	document.getElementById("main_frame").appendChild(submit);
}

function onMultiOption(title, multioption) {
	for (const [index,option] of multioption.entries()) {
		var input = document.createElement("input");
		input.type = "checkbox";
		input.id = option;
		input.name = "question";
		input.value = index;
		document.getElementById("main_frame").appendChild(input);
		document.getElementById("main_frame").innerHTML += " " + option + "</br>" + "</br>";
	}
	var submit = document.createElement("button");
	submit.innerHTML = "Submit";
	submit.onclick = function() {
		var answers = [];
		for (var input of document.getElementsByName("question")) {
			if (input.checked) {
				answers.push(Number(input.value))
			}
		}
		if (answers.length) {
			submitAnswer(title, { "MultiOption": answers });
		}
	}
	document.getElementById("main_frame").appendChild(submit);
}

function onOpen(title) {
	var textareaObj = document.createElement("textarea");
	textareaObj.id = title;
	textareaObj.placeholder = "Answer";
	document.getElementById("main_frame").appendChild(textareaObj);
	document.getElementById("main_frame").innerHTML += "</br>"
	var submit = document.createElement("button");
	submit.innerHTML = "Submit";
	submit.onclick = function() {
		var textareaObj = document.getElementById(title);
		if (textareaObj.value != "") {
			submitAnswer(title, { "Open": textareaObj.value });
		}
	}
	document.getElementById("main_frame").appendChild(submit);
}

function submitAnswer(title, answer) {
	var username = window.localStorage.getItem('Quiz_username');
	if (username == null) {
		return
	}
	let answerObject = { user: username, question: title, answer: answer };
	
	var xmlHttp = new XMLHttpRequest();
    xmlHttp.onreadystatechange = function() {
        if (xmlHttp.readyState == 4) {
			if (xmlHttp.status == 202) {
				onInfo("Submitted answer: " + xmlHttp.responseText);
			} else {
				onError(xmlHttp.responseText);
			}
		}
    }
	
    xmlHttp.open("POST", "/submit_answer");
    xmlHttp.send(JSON.stringify(answerObject));
}

function onRanking(ranking) {
	document.getElementById("sub_title").innerHTML = "Ranking";
	document.getElementById("q_nr").innerHTML = "";
	document.getElementById("main_frame").innerHTML = "";
	var table = document.createElement('table');
	var tr = document.createElement('tr');
	tr.innerHTML = "<tr><th></th><th>User</th><th>Score</th></tr>";
	table.appendChild(tr);
	for (var [index,score] of ranking.scores.entries()) {
		var tr = document.createElement('tr');
		score.unshift((index+1) + ".");
		score[2] += "/" + ranking.max_score;
		for (var el of score) {
			var td = document.createElement('td');
			td.innerHTML = el;
			tr.appendChild(td);
		}
		table.appendChild(tr);
	}
	document.getElementById("main_frame").appendChild(table);
}

function onFinished() {
	document.getElementById("sub_title").innerHTML = "No more questions, waiting for host to share ranking...";
	document.getElementById("q_nr").innerHTML = "";
	document.getElementById("main_frame").innerHTML = "";
}

function onClosed() {
	document.getElementById("sub_title").innerHTML = "Quiz server has been closed...";
	document.getElementById("q_nr").innerHTML = "";
	document.getElementById("main_frame").innerHTML = "";
	eventSource.close();
	window.localStorage.removeItem('Quiz_username');
}