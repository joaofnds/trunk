import { describe, expect, it } from "vitest";
import { ListSearch } from "./list-search.svelte.js";

describe(ListSearch, () => {
	it("marks the first entry, the best match, for each new text", () => {
		const search = new ListSearch(() => {});
		search.marked = 2;

		search.text = "shop";

		expect(search.text).toBe("shop");
		expect(search.marked).toBe(0);
	});

	it("shows the list from its top for each new text", () => {
		let shownFromTop = 0;
		const search = new ListSearch(() => {
			shownFromTop += 1;
		});

		search.text = "shop";

		expect(shownFromTop).toBe(1);
	});
});
