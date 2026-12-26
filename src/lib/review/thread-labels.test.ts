import { describe, expect, it } from "vitest";
import { ThreadBuilder } from "../../__tests__/helpers/thread-builder.js";
import { diffLabel, splitPath } from "./thread-labels.js";

describe("diffLabel", () => {
	it("is null for a note on a whole commit", () => {
		expect(diffLabel(new ThreadBuilder().build(), { split: true })).toBeNull();
	});

	it("shortens a single line", () => {
		const single = new ThreadBuilder().onLines({ start_line: 10 }).build();

		expect(diffLabel(single, { split: true })).toBe("L10");
	});

	it("names the old side in any diff", () => {
		const old = new ThreadBuilder()
			.onLines({ side: "Old", start_line: 10, end_line: 11 })
			.build();

		expect(diffLabel(old, { split: false })).toBe(
			"Comment on before lines 10–11",
		);
	});

	it("names the new side only in a split diff, which shows both", () => {
		const fresh = new ThreadBuilder()
			.onLines({ side: "New", start_line: 10, end_line: 11 })
			.build();

		expect(diffLabel(fresh, { split: false })).toBe("Comment on lines 10–11");
		expect(diffLabel(fresh, { split: true })).toBe(
			"Comment on after lines 10–11",
		);
	});
});

describe("splitPath", () => {
	it("keeps the slash with the directory", () => {
		expect(splitPath("src/lib/a.ts")).toEqual({
			directory: "src/lib/",
			name: "a.ts",
		});
	});

	it("leaves a file at the root without a directory", () => {
		expect(splitPath("a.ts")).toEqual({ directory: "", name: "a.ts" });
	});
});
