import { screen } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { eventsReachingDocument } from "./__tests__/helpers/app/events-reaching-document.js";
import { click, pressKey, rightClick } from "./drive-gestures.js";

afterEach(() => {
	document.body.innerHTML = "";
});

describe(rightClick, () => {
	it("sends the events a secondary click sends, in order, up to the document", () => {
		document.body.innerHTML = "<button>main</button>";
		const row = screen.getByRole("button", { name: "main" });
		const seen = eventsReachingDocument([
			"pointerdown",
			"mousedown",
			"contextmenu",
			"pointerup",
			"mouseup",
		]);

		rightClick(row);

		expect(seen.map(({ type, button }) => `${type} ${button}`)).toEqual([
			"pointerdown 2",
			"mousedown 2",
			"contextmenu 2",
			"pointerup 2",
			"mouseup 2",
		]);
	});

	it("lets the app replace the browser's own menu", () => {
		document.body.innerHTML = "<button>main</button>";
		const row = screen.getByRole("button", { name: "main" });
		let replaced = false;
		row.addEventListener("contextmenu", (event) => {
			event.preventDefault();
			replaced = event.defaultPrevented;
		});

		rightClick(row);

		expect(replaced).toBe(true);
	});
});

describe(click, () => {
	it("sends the events a pointer click sends, in order, up to the document", () => {
		document.body.innerHTML = "<button>Commit</button>";
		const button = screen.getByRole("button", { name: "Commit" });
		const seen = eventsReachingDocument([
			"pointerdown",
			"mousedown",
			"pointerup",
			"mouseup",
			"click",
		]);

		click(button);

		expect(seen.map(({ type }) => type)).toEqual([
			"pointerdown",
			"mousedown",
			"pointerup",
			"mouseup",
			"click",
		]);
	});

	it("focuses the control, as a pointer press does", () => {
		document.body.innerHTML = "<button>Commit</button>";
		const button = screen.getByRole("button", { name: "Commit" });

		click(button);

		expect(document.activeElement).toBe(button);
	});

	it("leaves focus where it was when the press's default is cancelled", () => {
		document.body.innerHTML =
			'<input aria-label="Summary"><button>Commit</button>';
		const field = screen.getByRole("textbox", { name: "Summary" });
		const button = screen.getByRole("button", { name: "Commit" });
		button.addEventListener("mousedown", (event) => event.preventDefault());
		field.focus();

		click(button);

		expect(document.activeElement).toBe(field);
	});
});

describe(pressKey, () => {
	it("sends keydown then keyup from the focused element up to the window", () => {
		document.body.innerHTML = "<textarea></textarea>";
		document.querySelector("textarea")?.focus();
		const seen: string[] = [];
		const record = (event: KeyboardEvent) =>
			seen.push(
				`${event.type} ${event.key} in ${(event.target as Element).tagName}`,
			);
		window.addEventListener("keydown", record);
		window.addEventListener("keyup", record);

		pressKey("Escape");

		window.removeEventListener("keydown", record);
		window.removeEventListener("keyup", record);
		expect(seen).toEqual([
			"keydown Escape in TEXTAREA",
			"keyup Escape in TEXTAREA",
		]);
	});

	it.each([
		["Meta", "metaKey"],
		["Cmd", "metaKey"],
		["Control", "ctrlKey"],
		["Ctrl", "ctrlKey"],
		["Alt", "altKey"],
		["Option", "altKey"],
		["Shift", "shiftKey"],
	] as const)("holds %s down as %s", (modifier, flag) => {
		let held: KeyboardEvent | undefined;
		document.addEventListener(
			"keydown",
			(event) => {
				held = event;
			},
			{ once: true },
		);

		pressKey(`${modifier}+Enter`);

		const flags = ["metaKey", "ctrlKey", "altKey", "shiftKey"] as const;
		expect(flags.filter((f) => held?.[f])).toEqual([flag]);
		expect(held?.key).toBe("Enter");
	});

	it.each([
		["+", "+ meta=false"],
		["Meta++", "+ meta=true"],
	])("presses the plus key itself for %s", (combo, expected) => {
		let pressed = "";
		document.addEventListener(
			"keydown",
			(event) => {
				pressed = `${event.key} meta=${event.metaKey}`;
			},
			{ once: true },
		);

		pressKey(combo);

		expect(pressed).toBe(expected);
	});

	it("names a modifier the platform does not have", () => {
		expect(() => pressKey("Hyper+K")).toThrow('"Hyper" is not a modifier');
	});
});
