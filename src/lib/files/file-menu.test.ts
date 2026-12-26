import { describe, expect, it } from "vitest";
import { pathMenuEntriesOf } from "./file-menu.js";

const REPO = "/repo";

describe("pathMenuEntriesOf", () => {
	it("offers the file's two paths when it was not renamed", () => {
		expect(
			pathMenuEntriesOf({ repoPath: REPO, path: "src/a.ts", oldPath: null }),
		).toEqual([
			{ text: "Copy Relative Path", value: "src/a.ts" },
			{ text: "Copy Absolute Path", value: "/repo/src/a.ts" },
		]);
	});

	it("names each side when the file was renamed", () => {
		expect(
			pathMenuEntriesOf({
				repoPath: REPO,
				path: "code/math-util.ts",
				oldPath: "code/util.ts",
			}),
		).toEqual([
			{ text: "Copy Relative Path", value: "code/math-util.ts" },
			{ text: "Copy Absolute Path", value: "/repo/code/math-util.ts" },
			{ text: "Copy Old Relative Path", value: "code/util.ts" },
			{ text: "Copy Old Absolute Path", value: "/repo/code/util.ts" },
		]);
	});

	it("writes absolute paths the way Windows does in a repository on Windows", () => {
		expect(
			pathMenuEntriesOf({
				repoPath: "C:\\work\\repo",
				path: "code/math-util.ts",
				oldPath: "code/util.ts",
			}),
		).toEqual([
			{ text: "Copy Relative Path", value: "code/math-util.ts" },
			{
				text: "Copy Absolute Path",
				value: "C:\\work\\repo\\code\\math-util.ts",
			},
			{ text: "Copy Old Relative Path", value: "code/util.ts" },
			{
				text: "Copy Old Absolute Path",
				value: "C:\\work\\repo\\code\\util.ts",
			},
		]);
	});
});
