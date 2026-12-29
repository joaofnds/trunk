import { describe, expect, it } from "vitest";
import { pathMenuEntriesOf } from "./file-menu.js";
import { pathKey } from "./file-status.js";

const REPO = "/repo";

describe(pathMenuEntriesOf, () => {
	it("offers the file's two paths when it was not renamed", () => {
		expect(
			pathMenuEntriesOf({
				repoPath: REPO,
				path: pathKey("src/a.ts"),
				oldPath: null,
			}),
		).toEqual([
			{ text: "Copy Relative Path", value: "src/a.ts" },
			{ text: "Copy Absolute Path", value: "/repo/src/a.ts" },
		]);
	});

	it("names each side when the file was renamed", () => {
		expect(
			pathMenuEntriesOf({
				repoPath: REPO,
				path: pathKey("code/math-util.ts"),
				oldPath: "code/util.ts",
			}),
		).toEqual([
			{ text: "Copy Relative Path", value: "code/math-util.ts" },
			{ text: "Copy Absolute Path", value: "/repo/code/math-util.ts" },
			{ text: "Copy Old Relative Path", value: "code/util.ts" },
			{ text: "Copy Old Absolute Path", value: "/repo/code/util.ts" },
		]);
	});

	it("copies a name that is not text the way it is shown", () => {
		expect(
			pathMenuEntriesOf({
				repoPath: REPO,
				path: pathKey("caf\\xe9.ts", [99, 97, 102, 233, 46, 116, 115]),
				oldPath: null,
			}),
		).toEqual([
			{ text: "Copy Relative Path", value: "caf\\xe9.ts" },
			{ text: "Copy Absolute Path", value: "/repo/caf\\xe9.ts" },
		]);
	});

	it("writes absolute paths the way Windows does in a repository on Windows", () => {
		expect(
			pathMenuEntriesOf({
				repoPath: "C:\\work\\repo",
				path: pathKey("code/math-util.ts"),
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
