import { describe, expect, it } from "vitest";
import { BuiltPage } from "./built-page.js";

describe("the macOS production startup bundle", () => {
	it("starts once, after its mount element and with its styles", async () => {
		const page = await BuiltPage.loadedOnMac();

		expect(page.errors).toEqual([]);
		expect(page.text).toBe("Ready");
		expect(page.color).toBe("rgb(1, 2, 3)");
		expect(page.starts).toBe(1);
	});

	it("opens a deferred view without starting again", async () => {
		const page = await BuiltPage.loadedOnMac();

		await page.openPanel();

		expect(page.text).toBe("Panel");
		expect(page.starts).toBe(1);
	});
});
