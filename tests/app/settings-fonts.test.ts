import { within } from "@testing-library/svelte";
import { afterEach, describe, expect, it } from "vitest";
import { chooseFont, openFontSettings } from "./drivers/font-settings.js";
import { remount, setup, teardown } from "./harness/index.js";

describe("the fonts setting", () => {
	afterEach(teardown);

	it("draws code in the chosen font, and still does after a relaunch", async () => {
		const app = await setup();
		await app.settled();
		const settings = await openFontSettings();

		await chooseFont(
			within(settings).getByRole("button", { name: "Monospace font: Default" }),
			"Menlo",
		);
		await app.settled();
		await remount();
		await app.settled();

		const { style } = document.documentElement;
		expect(style.getPropertyValue("--font-mono")).toMatch(/^"Menlo", /);
		expect(
			within(await openFontSettings()).getByRole("button", {
				name: "Monospace font: Menlo",
			}),
		).toBeTruthy();
	});
});
