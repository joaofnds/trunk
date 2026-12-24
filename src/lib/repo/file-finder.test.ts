import { describe, expect, it } from "vitest";
import type { TrackedFile } from "../command-replies.js";
import { createFileFinder } from "./file-finder.js";

function tracked(path: string, changed = false): TrackedFile {
	return { path, changed };
}

function paths(files: readonly TrackedFile[]): string[] {
	return files.map((f) => f.path);
}

describe("tracked file finder", () => {
	it("ranks changed files before unchanged ones", () => {
		const files = [
			tracked("src/alpha.ts"),
			tracked("src/beta.ts", true),
			tracked("src/gamma.ts"),
		];

		expect(paths(createFileFinder(files)(""))).toEqual([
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

		expect(paths(createFileFinder(files)("dfpnl"))).toEqual([
			"src/components/diff/DiffPanel.svelte",
		]);
	});

	it("drops a file whose path lacks the query's characters", () => {
		const files = [tracked("src/alpha.ts"), tracked("src/beta.ts")];

		expect(paths(createFileFinder(files)("zzz"))).toEqual([]);
	});

	it("drops a file whose characters appear out of order", () => {
		const files = [tracked("abc.ts")];

		expect(createFileFinder(files)("cba")).toEqual([]);
	});

	it("matches a mixed-case filename with a lowercase query", () => {
		const files = [tracked("src/RepoView.svelte")];

		expect(paths(createFileFinder(files)("repoview"))).toEqual([
			"src/RepoView.svelte",
		]);
	});

	it("ranks a contiguous match above a scattered one", () => {
		const files = [
			tracked("s/o/m/e/t/h/i/n/g.ts"),
			tracked("src/something.ts"),
		];

		expect(paths(createFileFinder(files)("something"))).toEqual([
			"src/something.ts",
			"s/o/m/e/t/h/i/n/g.ts",
		]);
	});

	it("ranks a filename match above a directory match", () => {
		const files = [tracked("panel/other.ts"), tracked("src/panel.ts")];

		expect(paths(createFileFinder(files)("panel"))).toEqual([
			"src/panel.ts",
			"panel/other.ts",
		]);
	});

	it("ranks a filename match above a directory match that shares the query", () => {
		const files = [tracked("panel/other.ts"), tracked("panel/src/panel.ts")];

		expect(paths(createFileFinder(files)("panel"))).toEqual([
			"panel/src/panel.ts",
			"panel/other.ts",
		]);
	});

	it("ranks a changed file first even when an unchanged one matches better", () => {
		const files = [tracked("panel.ts"), tracked("a/b/c/p/n/l.ts", true)];

		expect(paths(createFileFinder(files)("pnl"))[0]).toBe("a/b/c/p/n/l.ts");
	});

	it("breaks a tie by path so the order is stable", () => {
		const files = [tracked("b.ts"), tracked("a.ts")];

		expect(paths(createFileFinder(files)(""))).toEqual(["a.ts", "b.ts"]);
	});

	it("keeps an empty query's list in path order, whatever the lengths", () => {
		const files = [tracked("bb.ts"), tracked("a/z.ts")];

		expect(paths(createFileFinder(files)(""))).toEqual(["a/z.ts", "bb.ts"]);
	});

	it("ranks the shorter of two equal matches first, as the tighter fit", () => {
		const files = [tracked("a42-long.txt"), tracked("z42.txt")];

		expect(paths(createFileFinder(files)("42"))).toEqual([
			"z42.txt",
			"a42-long.txt",
		]);
	});

	it("ignores whitespace around the query", () => {
		const files = [tracked("src/alpha.ts")];

		expect(paths(createFileFinder(files)("  alpha  "))).toEqual([
			"src/alpha.ts",
		]);
	});
});
