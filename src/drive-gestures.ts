export function click(element: HTMLElement): void {
	const pointer = { bubbles: true, cancelable: true, button: 0 };

	element.dispatchEvent(new PointerEvent("pointerdown", pointer));
	if (element.dispatchEvent(new MouseEvent("mousedown", pointer))) {
		element.focus();
	}
	element.dispatchEvent(new PointerEvent("pointerup", pointer));
	element.dispatchEvent(new MouseEvent("mouseup", pointer));
	element.dispatchEvent(new MouseEvent("click", pointer));
}

export function rightClick(element: HTMLElement): void {
	const pointer = { bubbles: true, cancelable: true, button: 2 };

	element.dispatchEvent(new PointerEvent("pointerdown", pointer));
	element.dispatchEvent(new MouseEvent("mousedown", pointer));
	element.dispatchEvent(new MouseEvent("contextmenu", pointer));
	element.dispatchEvent(new PointerEvent("pointerup", pointer));
	element.dispatchEvent(new MouseEvent("mouseup", pointer));
}

const MODIFIERS: Record<string, "metaKey" | "ctrlKey" | "altKey" | "shiftKey"> =
	{
		Meta: "metaKey",
		Cmd: "metaKey",
		Control: "ctrlKey",
		Ctrl: "ctrlKey",
		Alt: "altKey",
		Option: "altKey",
		Shift: "shiftKey",
	};

export function pressKey(combo: string): void {
	const [, held, key] = /^(?:(.*)\+)?(.+)$/.exec(combo) ?? [];
	if (!key) throw new Error("name a key to press");

	const init: KeyboardEventInit = { key, bubbles: true, cancelable: true };
	const parts = held ? held.split("+") : [];
	for (const modifier of parts) {
		const flag = MODIFIERS[modifier];
		if (!flag) throw new Error(`"${modifier}" is not a modifier`);

		init[flag] = true;
	}
	const target = document.activeElement ?? document.body;

	target.dispatchEvent(new KeyboardEvent("keydown", init));
	target.dispatchEvent(new KeyboardEvent("keyup", init));
}
