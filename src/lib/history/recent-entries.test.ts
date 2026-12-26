import { describe, expect, it } from "vitest";
import { keepRecent } from "./recent-entries.js";

describe(keepRecent, () => {
	it("drops the least recent entry past the capacity", () => {
		const recent = new Map([
			["a", 1],
			["b", 2],
		]);

		keepRecent(recent, { key: "c", value: 3 }, 2);

		expect(Array.from(recent.keys())).toEqual(["b", "c"]);
	});

	it("makes an entry it holds already the most recent", () => {
		const recent = new Map([
			["a", 1],
			["b", 2],
		]);

		keepRecent(recent, { key: "a", value: 4 }, 2);

		expect(Array.from(recent)).toEqual([
			["b", 2],
			["a", 4],
		]);
	});
});
