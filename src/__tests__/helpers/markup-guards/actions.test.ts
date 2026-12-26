import { describe, expect, it } from "vitest";
import { actions } from "./actions.js";

describe(actions, () => {
	it.each([
		{ taking: "alone", markup: "<p use:follow></p>" },
		{ taking: "with a value", markup: "<p use:follow={speed}></p>" },
		{ taking: "from an object", markup: "<p use:follow.links></p>" },
		{
			taking: "inside a block",
			markup: "{#if open}<p use:follow></p>{/if}",
		},
	])("finds an action taken $taking", ({ markup }) => {
		expect(actions(`<h1>Links</h1>\n${markup}`)).toEqual([
			expect.stringMatching(/^use:follow.* at line 2$/),
		]);
	});

	it("leaves an attachment", () => {
		expect(actions("<p {@attach follow}></p>")).toEqual([]);
	});
});
