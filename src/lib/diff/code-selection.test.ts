import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { press } from "../../__tests__/helpers/press-text.js";
import { installCodeSelection, selectableCode } from "./code-selection.js";

let uninstall: () => void;

beforeEach(() => {
	document.body.innerHTML = `
		<div data-code-selection>
			<span data-code-line="old" data-row="0"><span id="old">a</span></span>
			<span data-code-line="new" data-row="0"><span id="new">b</span></span>
			<button id="control">Comment</button>
			<div data-prose><p id="comment">a comment</p></div>
		</div>
		<div data-code-selection id="card">
			<span data-code-line data-row="0"><span id="excerpt">c</span></span>
		</div>`;
	uninstall = installCodeSelection(document);
});

afterEach(() => {
	uninstall();
	document.body.replaceChildren();
});

describe(installCodeSelection, () => {
	it("lets a selection reach only prose before a press in code", () => {
		expect(selectableCode(document)).toBeUndefined();
	});

	it.each(["old", "new"])(
		"lets a selection reach the %s side a press lands in",
		(side) => {
			press(document.getElementById(side));

			expect(selectableCode(document)?.side).toBe(side);
		},
	);

	it("follows the next press to the surface it is in", () => {
		press(document.getElementById("old"));

		press(document.getElementById("excerpt"));

		expect(selectableCode(document)).toEqual({
			surface: document.getElementById("card"),
			side: "",
		});
	});

	it("follows the next press to the side it is in", () => {
		press(document.getElementById("old"));

		press(document.getElementById("new"));

		expect(selectableCode(document)?.side).toBe("new");
	});

	it("leaves the code for prose a press lands in", () => {
		press(document.getElementById("old"));

		press(document.getElementById("comment"));

		expect(selectableCode(document)).toBeUndefined();
	});

	it("takes the code a secondary press lands in after prose", () => {
		press(document.getElementById("new"), { button: 2 });

		expect(selectableCode(document)?.side).toBe("new");
	});

	it("stops listening once uninstalled", () => {
		uninstall();

		press(document.getElementById("old"));

		expect(selectableCode(document)).toBeUndefined();
	});

	describe("when the press keeps the selection", () => {
		it.each([
			{ name: "a shift press", id: "new", init: { shiftKey: true } },
			{ name: "a secondary press", id: "new", init: { button: 2 } },
			{ name: "a control press", id: "new", init: { ctrlKey: true } },
			{ name: "a press on a control", id: "control", init: {} },
		])("stays where it was through $name", ({ id, init }) => {
			press(document.getElementById("old"));

			press(document.getElementById(id), init);

			expect(selectableCode(document)?.side).toBe("old");
		});
	});
});
