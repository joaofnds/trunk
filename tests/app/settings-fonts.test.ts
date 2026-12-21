import { fireEvent, screen, within } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { remount, setup, teardown } from "./harness/index.js";

/** The Settings dialog, showing its fonts. */
async function fontSettings(): Promise<HTMLElement> {
	await fireEvent.keyDown(window, { key: ",", metaKey: true });
	const dialog = await screen.findByRole("dialog", { name: "Settings" });
	await fireEvent.click(within(dialog).getByRole("option", { name: "Fonts" }));

	return dialog;
}

/** Chooses `family` by its name, which finds it among the fonts of a Mac and
 *  names it anywhere the installed ones cannot be listed. */
async function choose(control: HTMLElement, family: string): Promise<void> {
	await fireEvent.click(control);
	const field = await screen.findByRole("combobox", { name: "Find a font" });
	await fireEvent.input(field, { target: { value: family } });
	await fireEvent.click(await screen.findByRole("option", { name: family }));
}

describe("the fonts setting", () => {
	afterEach(teardown);

	it("draws code in the chosen font, and still does after a relaunch", async () => {
		const app = await setup();
		await app.settled();
		const settings = await fontSettings();

		await choose(
			within(settings).getByRole("button", { name: "Monospace font: Default" }),
			"Menlo",
		);
		await app.settled();
		await remount();
		await app.settled();

		const { style } = document.documentElement;
		expect(style.getPropertyValue("--font-mono")).toMatch(/^"Menlo", /);
		expect(
			within(await fontSettings()).getByRole("button", {
				name: "Monospace font: Menlo",
			}),
		).toBeTruthy();
	});
});
