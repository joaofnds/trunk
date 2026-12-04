export function sinks(html: string): void {
	document.body.innerHTML = html;
	document.body.innerHTML += html;
	document.body.outerHTML = html;
	document.body.insertAdjacentHTML("beforeend", html);
	document.body.setHTMLUnsafe(html);
	document.createRange().createContextualFragment(html);
	new DOMParser().parseFromString(html, "text/html");
	document.write(html);
	document.writeln(html);
	document.createElement("iframe").srcdoc = html;
}
