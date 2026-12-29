export function tripleClick(id: string, init: MouseEventInit = {}) {
	const press = new MouseEvent("mousedown", {
		bubbles: true,
		cancelable: true,
		button: 0,
		detail: 3,
		...init,
	});
	document.getElementById(id)?.dispatchEvent(press);

	return press;
}

export function selectedText() {
	return document.getSelection()?.toString();
}
