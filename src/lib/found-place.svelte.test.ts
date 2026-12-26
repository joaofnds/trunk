import { beforeEach, describe, expect, it } from "vitest";
import { FoundPlace } from "./found-place.svelte.js";

describe(FoundPlace, () => {
	let words = $state.raw<readonly string[]>([]);
	let place: FoundPlace<string>;

	beforeEach(() => {
		words = ["tag", "table", "commit", "tab"];
		place = new FoundPlace((text) =>
			words.filter((word) => word.startsWith(text)),
		);
	});

	it("is on no match until it looks for something", () => {
		expect(place.total).toBe(0);
		expect(place.match).toBeUndefined();
	});

	it("starts on the first match", () => {
		place.lookFor("ta");

		expect(place.total).toBe(3);
		expect(place.match).toBe("tag");
	});

	it("goes back to the first match for another text", () => {
		place.lookFor("ta");
		place.step(1);

		place.lookFor("tab");

		expect(place.match).toBe("table");
	});

	it("steps around the ends", () => {
		place.lookFor("ta");

		place.step(-1);
		const last = place.match;
		place.step(1);

		expect([last, place.match]).toEqual(["tab", "tag"]);
	});

	it("stays on the last match when there are fewer than before", () => {
		place.lookFor("ta");
		place.step(-1);

		words = ["tag", "table"];

		expect(place.match).toBe("table");
	});

	it("asks anew for a match that is alone", () => {
		place.lookFor("com");
		const asked = place.asked;

		place.step(1);

		expect(place.match).toBe("commit");
		expect(place.asked).not.toBe(asked);
	});

	it("goes nowhere when nothing matches", () => {
		place.lookFor("branch");

		place.step(1);

		expect(place.index).toBe(0);
		expect(place.match).toBeUndefined();
	});
});
