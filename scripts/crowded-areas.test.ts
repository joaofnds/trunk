import { describe, expect, it } from "vitest";
import { crowdedAreas } from "./crowded-areas.js";

describe(crowdedAreas, () => {
	it("names an area that holds more than its limit", () => {
		const sources = new Map([["src/page.ts", "// One.\n// Two.\na();\nb();"]]);

		expect(crowdedAreas(sources, { src: 499 })).toEqual([
			"src holds 500.0 in a thousand, over its 499",
		]);
	});

	it("passes an area that holds as much as its limit", () => {
		const sources = new Map([["src/page.ts", "// One.\n// Two.\na();\nb();"]]);

		expect(crowdedAreas(sources, { src: 500 })).toEqual([]);
	});

	it("counts the files of an area together", () => {
		const sources = new Map([
			["src/page.ts", "// One.\na();"],
			["src/tab.ts", "b();\nc();"],
		]);

		expect(crowdedAreas(sources, { src: 0 })).toEqual([
			"src holds 250.0 in a thousand, over its 0",
		]);
	});

	it("counts a folder with a limit of its own apart from the one it is in", () => {
		const sources = new Map([
			["src/page.ts", "a();"],
			["src/lib/tab.ts", "// One."],
		]);

		expect(crowdedAreas(sources, { src: 0, "src/lib": 0 })).toEqual([
			"src/lib holds 1000.0 in a thousand, over its 0",
		]);
	});

	it.each([
		[
			"the sections clippy asks for",
			"/// # Errors\n///\n/// When shut.\nfn a() {}\n",
		],
		["a line that only opens or closes a comment", "/**\n */\na();"],
		["code", "a();\nb();"],
	])("leaves out %s", (_, source) => {
		expect(crowdedAreas(new Map([["src/a.rs", source]]), { src: 0 })).toEqual(
			[],
		);
	});

	it("counts the words that stand over the sections clippy asks for", () => {
		const source = "/// Shuts it.\n/// # Errors\n/// When shut.\nfn a() {}";

		expect(crowdedAreas(new Map([["src/a.rs", source]]), { src: 0 })).toEqual([
			"src holds 250.0 in a thousand, over its 0",
		]);
	});
});
