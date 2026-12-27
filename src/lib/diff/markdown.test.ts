import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { isMarkdownPath, renderMarkdownDiff } from "./markdown.js";

let host: RepositoryReadHost;

describe(isMarkdownPath, () => {
	it.each([
		"README.md",
		"docs/GUIDE.MARKDOWN",
		"notes.mdown",
		"x.mkd",
		"Deep/Path.Md",
	])("takes %s for Markdown", (path) => {
		expect(isMarkdownPath(path)).toBe(true);
	});

	it.each(["Component.mdx", "main.rs", "styles.css", "noext", "a.md.ts"])(
		"takes %s for something else",
		(path) => {
			expect(isMarkdownPath(path)).toBe(false);
		},
	);
});

describe(renderMarkdownDiff, () => {
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.seedResponse("render_markdown_diff", {
			rows: [],
			changedLines: [],
			whitespaceOnly: false,
		});
	});

	it("invokes render_markdown_diff with both revs and the whitespace flag", async () => {
		const before = { type: "index" } as const;
		const after = { type: "workingTree" } as const;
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
		const before = { type: "commit", oid: "p" } as const;
		const after = { type: "commit", oid: "c" } as const;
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
