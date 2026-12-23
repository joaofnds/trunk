import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { isMarkdownPath, renderMarkdownDiff } from "./markdown.js";
import { afterRev, beforeRev } from "./rev-spec.js";

let host: RepositoryReadHost;

describe("isMarkdownPath", () => {
	it("detects the four allowed markdown extensions, case-insensitively", () => {
		for (const p of [
			"README.md",
			"docs/GUIDE.MARKDOWN",
			"notes.mdown",
			"x.mkd",
			"Deep/Path.Md",
		]) {
			expect(isMarkdownPath(p)).toBe(true);
		}
	});

	it("excludes .mdx and non-markdown files", () => {
		for (const p of [
			"Component.mdx",
			"main.rs",
			"styles.css",
			"noext",
			"a.md.ts",
		]) {
			expect(isMarkdownPath(p)).toBe(false);
		}
	});
});

describe("renderMarkdownDiff", () => {
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("render_markdown_diff", {
			rows: [],
			whitespaceOnly: false,
		});
	});

	it("invokes render_markdown_diff with both revs and the whitespace flag", async () => {
		const before = beforeRev("unstaged", null);
		const after = afterRev("unstaged", "");
		await renderMarkdownDiff({
			repoPath: "/repo",
			path: "README.md",
			oldPath: null,
			before,
			after,
			ignoreWhitespace: true,
			contextLines: 3,
		});
		expect(host.sent("render_markdown_diff")).toEqual([
			{
				path: "/repo",
				assetRepo: "/repo",
				filePath: "README.md",
				oldPath: null,
				beforeRev: before,
				afterRev: after,
				ignoreWhitespace: true,
				contextLines: 3,
			},
		]);
	});

	it("sends a renamed file's old path so the before side is read from it", async () => {
		const before = beforeRev("commit", "p");
		const after = afterRev("commit", "c");
		await renderMarkdownDiff({
			repoPath: "/repo",
			path: "docs/new.md",
			oldPath: "docs/old.md",
			before,
			after,
			ignoreWhitespace: false,
			contextLines: 3,
		});
		expect(host.sent("render_markdown_diff")).toMatchObject([
			{ filePath: "docs/new.md", oldPath: "docs/old.md" },
		]);
	});
});
