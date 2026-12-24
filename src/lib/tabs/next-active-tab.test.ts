import { describe, expect, it } from "vitest";
import {
	folded,
	grouped,
	stripOf,
} from "../../__tests__/helpers/tab-strips.js";
import {
	activeAfterClose,
	activeAfterFold,
	firstShownBesides,
} from "./next-active-tab.js";

describe("activeAfterClose", () => {
	it("activates the tab to the right of the closing tab", () => {
		const strip = stripOf("a", "b", "c");

		expect(activeAfterClose(strip, "b")).toBe("c");
	});

	it("passes over the tabs of a folded group", () => {
		const strip = folded(
			grouped(["a", "b", "c", "d", "e"], { work: ["c", "d"] }),
			"work",
		);

		expect(activeAfterClose(strip, "b")).toBe("e");
	});

	it("activates the nearest tab to the left when none shows to the right", () => {
		const strip = folded(grouped(["a", "b", "c"], { work: ["c"] }), "work");

		expect(activeAfterClose(strip, "b")).toBe("a");
	});

	it("keeps to the closing tab's own group before leaving it", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		expect(activeAfterClose(strip, "c")).toBe("b");
	});

	describe("when every other tab sits in a folded group", () => {
		it("activates the tab that takes the closing tab's place", () => {
			const strip = folded(
				grouped(["a", "b", "c"], { work: ["b", "c"] }),
				"work",
			);

			expect(activeAfterClose(strip, "a")).toBe("b");
		});
	});

	describe("when it is the only tab", () => {
		it("has no tab to activate", () => {
			expect(activeAfterClose(stripOf("a"), "a")).toBeNull();
		});
	});
});

describe("activeAfterFold", () => {
	it("keeps the active tab when it sits outside the folding group", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(activeAfterFold(strip, { groupId: "work", activeId: "a" })).toBe(
			"a",
		);
	});

	it("activates the nearest tab to the right of the group", () => {
		const strip = grouped(["a", "b", "c", "d"], { work: ["b", "c"] });

		expect(activeAfterFold(strip, { groupId: "work", activeId: "b" })).toBe(
			"d",
		);
	});

	it("activates the nearest tab to the left when none sits to the right", () => {
		const strip = grouped(["a", "b", "c"], { work: ["b", "c"] });

		expect(activeAfterFold(strip, { groupId: "work", activeId: "c" })).toBe(
			"a",
		);
	});

	it("passes over the tabs of groups already folded", () => {
		const strip = folded(
			grouped(["a", "b", "c", "d"], { work: ["a", "b"], play: ["c"] }),
			"play",
		);

		expect(activeAfterFold(strip, { groupId: "work", activeId: "a" })).toBe(
			"d",
		);
	});

	it("activates a tab inside another open group", () => {
		const strip = grouped(["a", "b"], { work: ["a"], play: ["b"] });

		expect(activeAfterFold(strip, { groupId: "work", activeId: "a" })).toBe(
			"b",
		);
	});

	describe("when every other tab sits in a folded group", () => {
		it("has no tab to activate", () => {
			const strip = folded(
				grouped(["a", "b"], { work: ["a"], play: ["b"] }),
				"play",
			);

			expect(
				activeAfterFold(strip, { groupId: "work", activeId: "a" }),
			).toBeNull();
		});
	});
});

describe("firstShownBesides", () => {
	it("picks the first tab no folded group hides", () => {
		const strip = folded(
			grouped(["a", "b", "c", "d"], { work: ["a", "b"] }),
			"work",
		);

		expect(firstShownBesides(strip, "d")).toBe("c");
	});

	describe("when every other tab sits in a folded group", () => {
		it("picks the tab that takes the closing tab's place", () => {
			const strip = folded(
				grouped(["a", "b", "c"], { work: ["b", "c"] }),
				"work",
			);

			expect(firstShownBesides(strip, "a")).toBe("b");
		});
	});
});
