import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { installSideLock } from "./selection-side.js";

let uninstall: () => void;

beforeEach(() => {
	document.body.innerHTML = `
		<div data-code-selection>
			<span data-code-line="old" data-row="0"><span id="old">a</span></span>
			<span data-code-line="new" data-row="0"><span id="new">b</span></span>
		</div>
		<p id="outside">prose</p>`;
	uninstall = installSideLock(document);
});

afterEach(() => {
	uninstall();
	document.body.replaceChildren();
});

function press(id: string, init: MouseEventInit = {}) {
	document
		.getElementById(id)
		?.dispatchEvent(
			new MouseEvent("pointerdown", { bubbles: true, button: 0, ...init }),
		);
}

function lockedSide() {
	return document.querySelector<HTMLElement>("[data-code-selection]")?.dataset
		.selectingSide;
}

describe(installSideLock, () => {
	it.each(["old", "new"])(
		"locks the surface to the %s side a press starts in",
		(side) => {
			press(side);

			expect(lockedSide()).toBe(side);
		},
	);

	it("moves the lock to the side the next press starts in", () => {
		press("old");

		press("new");

		expect(lockedSide()).toBe("new");
	});

	it("releases the lock on a press outside code", () => {
		press("old");

		press("outside");

		expect(lockedSide()).toBeUndefined();
	});

	it("stops listening once uninstalled", () => {
		uninstall();

		press("old");

		expect(lockedSide()).toBeUndefined();
	});

	describe("when the press extends or keeps the selection", () => {
		it.each([
			{ name: "a shift press", init: { shiftKey: true } },
			{ name: "a secondary press", init: { button: 2 } },
			{ name: "a control press", init: { ctrlKey: true } },
		])("keeps the lock through $name on the other side", ({ init }) => {
			press("old");

			press("new", init);

			expect(lockedSide()).toBe("old");
		});
	});
});
