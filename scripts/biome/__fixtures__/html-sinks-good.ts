export function writes(text: string): string {
	document.body.textContent = text;
	document.body.insertAdjacentText("beforeend", text);
	document.body.append(document.createElement("b"));
	void new WritableStream<string>().getWriter().write(text);

	return document.body.innerHTML;
}
