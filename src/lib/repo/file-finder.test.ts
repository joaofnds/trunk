import { describe, expect, it } from "vitest";
import {
	pathsOf,
	tracked,
} from "../../__tests__/helpers/repo/tracked-files.js";
import { createFileFinder } from "./file-finder.js";

describe(createFileFinder, () => {
	it("ranks changed files before unchanged ones", () => {
		const files = [
			tracked("src/alpha.ts"),
			tracked("src/beta.ts", { changed: true }),
			tracked("src/gamma.ts"),
		];

		expect(pathsOf(createFileFinder(files)(""))).toEqual([
			"src/beta.ts",
			"src/alpha.ts",
			"src/gamma.ts",
		]);
	});

	it("lists every tracked file when the query is empty", () => {
		const files = [tracked("a.ts"), tracked("b.ts")];

		expect(createFileFinder(files)("")).toHaveLength(2);
	});

	it("keeps a file whose path contains the query's characters in order", () => {
		const files = [tracked("src/components/diff/DiffPanel.svelte")];

		expect(pathsOf(createFileFinder(files)("dfpnl"))).toEqual([
			"src/components/diff/DiffPanel.svelte",
		]);
	});

	it("drops a file whose path lacks the query's characters", () => {
		const files = [tracked("src/alpha.ts"), tracked("src/beta.ts")];

		expect(pathsOf(createFileFinder(files)("zzz"))).toEqual([]);
	});

	it("drops a file whose characters appear out of order", () => {
		const files = [tracked("abc.ts")];

		expect(createFileFinder(files)("cba")).toEqual([]);
	});

	it("matches a mixed-case filename with a lowercase query", () => {
		const files = [tracked("src/RepoView.svelte")];

		expect(pathsOf(createFileFinder(files)("repoview"))).toEqual([
			"src/RepoView.svelte",
		]);
	});

	it("ranks a contiguous match above a scattered one", () => {
		const files = [
			tracked("s/o/m/e/t/h/i/n/g.ts"),
			tracked("src/something.ts"),
		];

		expect(pathsOf(createFileFinder(files)("something"))).toEqual([
			"src/something.ts",
			"s/o/m/e/t/h/i/n/g.ts",
		]);
	});

	it("ranks a filename match above a directory match", () => {
		const files = [tracked("panel/other.ts"), tracked("src/panel.ts")];

		expect(pathsOf(createFileFinder(files)("panel"))).toEqual([
			"src/panel.ts",
			"panel/other.ts",
		]);
	});

	it("ranks a filename match above a directory match that shares the query", () => {
		const files = [tracked("panel/other.ts"), tracked("panel/src/panel.ts")];

		expect(pathsOf(createFileFinder(files)("panel"))).toEqual([
			"panel/src/panel.ts",
			"panel/other.ts",
		]);
	});

	it("ranks a changed file first even when an unchanged one matches better", () => {
		const files = [
			tracked("panel.ts"),
			tracked("a/b/c/p/n/l.ts", { changed: true }),
		];

		expect(pathsOf(createFileFinder(files)("pnl"))[0]).toBe("a/b/c/p/n/l.ts");
	});

	it("breaks a tie by path so the order is stable", () => {
		const files = [tracked("b.ts"), tracked("a.ts")];

		expect(pathsOf(createFileFinder(files)(""))).toEqual(["a.ts", "b.ts"]);
	});

	it("keeps an empty query's list in path order, whatever the lengths", () => {
		const files = [tracked("bb.ts"), tracked("a/z.ts")];

		expect(pathsOf(createFileFinder(files)(""))).toEqual(["a/z.ts", "bb.ts"]);
	});

	it("ranks the shorter of two equal matches first, as the tighter fit", () => {
		const files = [tracked("a42-long.txt"), tracked("z42.txt")];

		expect(pathsOf(createFileFinder(files)("42"))).toEqual([
			"z42.txt",
			"a42-long.txt",
		]);
	});

	it("ignores whitespace around the query", () => {
		const files = [tracked("src/alpha.ts")];

		expect(pathsOf(createFileFinder(files)("  alpha  "))).toEqual([
			"src/alpha.ts",
		]);
	});
});
