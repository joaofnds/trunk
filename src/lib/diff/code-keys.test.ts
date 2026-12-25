import { afterEach, describe, expect, it } from "vitest";
import { codeKeys, lineRowFrom } from "./code-keys.js";

afterEach(() => {
	document.body.replaceChildren();
});

function surface(withSides = false): {
	pressed: readonly string[];
	code: HTMLElement;
} {
	document.body.innerHTML = `<div id="code"><button id="grip">12</button></div>`;
	const code = document.querySelector<HTMLElement>("#code");
	if (!code) throw new Error("Missing code fixture");

	const pressed: string[] = [];
	codeKeys({
		step: (by) => pressed.push(`step ${by}`),
		open: () => pressed.push("open"),
		...(withSides && {
			toSide: (side: "old" | "new") => pressed.push(`side ${side}`),
		}),
	})(code);
	return { pressed, code };
}

function press(target: Element, key: string, init: KeyboardEventInit = {}) {
	const event = new KeyboardEvent("keydown", {
		key,
		bubbles: true,
		cancelable: true,
		...init,
	});
	target.dispatchEvent(event);
	return event;
}

describe(codeKeys, () => {
	it("steps down and up through the lines", () => {
		const { pressed, code } = surface();

		press(code, "ArrowDown");
		press(code, "ArrowUp");

		expect(pressed).toEqual(["step 1", "step -1"]);
	});

	it("opens the line on Enter", () => {
		const { pressed, code } = surface();

		press(code, "Enter");

		expect(pressed).toEqual(["open"]);
	});

	it("keeps the page from scrolling on a key it takes", () => {
		const { code } = surface();

		const event = press(code, "ArrowDown");

		expect(event.defaultPrevented).toBe(true);
	});

	it("moves between the halves of a split row", () => {
		const { pressed, code } = surface(true);

		press(code, "ArrowLeft");
		press(code, "ArrowRight");

		expect(pressed).toEqual(["side old", "side new"]);
	});

	it("leaves Left and Right to scrolling where the code has one side", () => {
		const { pressed, code } = surface();

		const event = press(code, "ArrowRight");

		expect(pressed).toEqual([]);
		expect(event.defaultPrevented).toBe(false);
	});

	it("leaves a control inside the code its own keys", () => {
		const { pressed } = surface();
		const grip = document.querySelector("#grip");
		if (!grip) throw new Error("Missing grip");

		press(grip, "Enter");
		press(grip, "ArrowDown");

		expect(pressed).toEqual([]);
	});

	it("leaves a key held with a modifier to its shortcut", () => {
		const { pressed, code } = surface();

		press(code, "ArrowDown", { shiftKey: true });
		press(code, "ArrowUp", { metaKey: true });

		expect(pressed).toEqual([]);
	});

	it("marks the code as moved by the keys until the pointer presses it", () => {
		const { code } = surface();

		press(code, "ArrowDown");
		const keyed = code.hasAttribute("data-keyed");
		code.dispatchEvent(new MouseEvent("pointerdown", { bubbles: true }));

		expect(keyed).toBe(true);
		expect(code.hasAttribute("data-keyed")).toBe(false);
	});

	it("makes the code a stop in the Tab order that reads as read-only text", () => {
		const { code } = surface();

		expect(code.tabIndex).toBe(0);
		expect(code.getAttribute("role")).toBe("textbox");
		expect(code.getAttribute("aria-readonly")).toBe("true");
		expect(code.getAttribute("aria-multiline")).toBe("true");
		expect(code.getAttribute("aria-label")).toBe("Code");
	});

	it("takes the stop away again once detached", () => {
		document.body.innerHTML = `<div id="code"></div>`;
		const code = document.querySelector<HTMLElement>("#code");
		if (!code) throw new Error("Missing code fixture");

		const detach = codeKeys({ step: () => {}, open: () => {} })(code);

		detach?.();

		expect(code.hasAttribute("tabindex")).toBe(false);
		expect(code.hasAttribute("role")).toBe(false);
		expect(code.hasAttribute("aria-label")).toBe(false);
	});

	it("stops taking keys once detached", () => {
		document.body.innerHTML = `<div id="code"></div>`;
		const code = document.querySelector<HTMLElement>("#code");
		if (!code) throw new Error("Missing code fixture");

		const pressed: string[] = [];
		const detach = codeKeys({
			step: (by) => pressed.push(`step ${by}`),
			open: () => pressed.push("open"),
		})(code);

		detach?.();
		press(code, "ArrowDown");

		expect(pressed).toEqual([]);
	});
});

describe(lineRowFrom, () => {
	const LINES = new Set([1, 2, 4]);
	const holdsLine = (row: number) => LINES.has(row);

	it("finds the first row holding a line going down", () => {
		expect(lineRowFrom(3, 1, 6, holdsLine)).toBe(4);
	});

	it("finds the first row holding a line going up", () => {
		expect(lineRowFrom(3, -1, 6, holdsLine)).toBe(2);
	});

	it("takes the row it starts on when that row holds a line", () => {
		expect(lineRowFrom(2, 1, 6, holdsLine)).toBe(2);
	});

	it("finds nothing past the last row", () => {
		expect(lineRowFrom(5, 1, 6, holdsLine)).toBeNull();
	});

	it("finds nothing above the first row", () => {
		expect(lineRowFrom(0, -1, 6, holdsLine)).toBeNull();
	});
});
