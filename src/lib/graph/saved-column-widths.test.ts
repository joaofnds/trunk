import { beforeEach, describe, expect, it } from "vitest";
import { FakePreferences } from "../../__tests__/helpers/fake-preferences.js";
import { columnFloors } from "./column-widths.js";
import { loadUserWidths, saveUserWidths } from "./saved-column-widths.js";

const notARecord = [
	["a number", 7],
	["a string", "wide"],
	["a list", [180]],
] as const;

const unusableWidths = [
	["null", null],
	["a string", "120"],
	["NaN", Number.NaN],
	["negative", -40],
	["zero", 0],
] as const;

let preferences: FakePreferences;
beforeEach(() => {
	preferences = FakePreferences.install();
});

describe("user widths", () => {
	const floors = columnFloors((text) => text.length * 7);

	it("finds none in a repository where nothing is stored", async () => {
		expect(await loadUserWidths("/repo/a", floors)).toEqual({});
	});

	it("returns what the user set in that repository", async () => {
		await saveUserWidths("/repo/a", { ref: 180, author: 213 });

		expect(await loadUserWidths("/repo/a", floors)).toEqual({
			ref: 180,
			author: 213,
		});
	});

	it("keeps each repository's widths to that repository", async () => {
		await saveUserWidths("/repo/a", { ref: 180 });

		expect(await loadUserWidths("/repo/b", floors)).toEqual({});
	});

	it("returns a wide stored width as it was stored", async () => {
		await saveUserWidths("/repo/a", { graph: 900 });

		const widths = await loadUserWidths("/repo/a", floors);
		expect(widths.graph).toBe(900);
	});

	it("lands saves for one repository in the order they were made", async () => {
		const write = preferences.holdNextWrite();

		const first = saveUserWidths("/repo/a", { author: 213 });
		const second = saveUserWidths("/repo/a", {});
		write.release();
		await Promise.all([first, second]);

		expect(await loadUserWidths("/repo/a", floors)).toEqual({});
	});

	it("keeps both of two saves for different repositories made together", async () => {
		const write = preferences.holdNextWrite();

		const first = saveUserWidths("/repo/a", { author: 213 });
		const second = saveUserWidths("/repo/b", { ref: 180 });
		write.release();
		await Promise.all([first, second]);

		expect(await loadUserWidths("/repo/a", floors)).toEqual({ author: 213 });
		expect(await loadUserWidths("/repo/b", floors)).toEqual({ ref: 180 });
	});

	it("reads a save made before it once that save has landed", async () => {
		const write = preferences.holdNextWrite();

		const saved = saveUserWidths("/repo/a", { author: 213 });
		const loaded = loadUserWidths("/repo/a", floors);
		write.release();
		await saved;

		expect(await loaded).toEqual({ author: 213 });
	});

	describe("when a stored entry is not a record of widths", () => {
		it.each(notARecord)(
			"leaves every column to its fit for %s",
			async (_name, value) => {
				preferences.saved.set("column_user_widths:/repo/a", value);

				expect(await loadUserWidths("/repo/a", floors)).toEqual({});
			},
		);
	});

	describe("when a stored width is not usable", () => {
		it.each(unusableWidths)(
			"leaves the column to its fit for %s",
			async (_name, value) => {
				preferences.saved.set("column_user_widths:/repo/a", {
					ref: 200,
					author: value,
				});

				expect(await loadUserWidths("/repo/a", floors)).toEqual({
					ref: 200,
				});
			},
		);
	});

	it("drops a stored name that is not a sized column", async () => {
		preferences.saved.set("column_user_widths:/repo/a", {
			ref: 200,
			message: 300,
			nonsense: 40,
		});

		expect(await loadUserWidths("/repo/a", floors)).toEqual({ ref: 200 });
	});

	it("rounds a stored width and holds it to the column's floor", async () => {
		preferences.saved.set("column_user_widths:/repo/a", {
			ref: 200.6,
			author: 1,
		});

		expect(await loadUserWidths("/repo/a", floors)).toEqual({
			ref: 201,
			author: floors.author,
		});
	});
});
