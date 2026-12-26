import { fireEvent } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished } from "vitest";
import { recordHeardInput } from "../../__tests__/helpers/updates/heard-input.js";
import { refuseInputWhile } from "./refused-input.js";

describe(refuseInputWhile, () => {
	let frozen: boolean;
	let heard: readonly string[];
	let page: HTMLElement;
	beforeEach(() => {
		frozen = true;
		page = document.body.appendChild(document.createElement("section"));
		onTestFinished(() => page.remove());
		onTestFinished(refuseInputWhile(() => frozen));
		heard = recordHeardInput();
	});

	it.each([
		{ input: "a key", act: () => fireEvent.keyDown(page, { key: "t" }) },
		{
			input: "typed text",
			act: () =>
				fireEvent(
					page,
					new InputEvent("beforeinput", { bubbles: true, cancelable: true }),
				),
		},
		{ input: "a press", act: () => fireEvent.pointerDown(page) },
		{ input: "a click", act: () => fireEvent.click(page) },
	])(
		"keeps $input from the window and from its own effect",
		async ({ act }) => {
			const ownEffectKept = await act();

			expect(heard).toEqual([]);
			expect(ownEffectKept).toBe(false);
		},
	);

	it("keeps text that cannot be refused from the window", async () => {
		await fireEvent.input(page);

		expect(heard).toEqual([]);
	});

	it("lets a mouse release end a drag begun before", async () => {
		await fireEvent.mouseUp(page);

		expect(heard).toEqual(["mouseup"]);
	});

	it("leaves the update panel usable", async () => {
		page.setAttribute("data-update-panel", "");

		await fireEvent.click(page);

		expect(heard).toEqual(["click"]);
	});

	it("lets input through again afterwards", async () => {
		frozen = false;

		await fireEvent.keyDown(page, { key: "t" });

		expect(heard).toEqual(["keydown"]);
	});
});
