import { describe, expect, it, vi } from "vitest";
import type { BackendCall } from "../__tests__/helpers/backend-call.js";
import type { CommandName } from "./invoke.js";
import { isMarkdownPath, renderMarkdownDiff } from "./markdown.js";
import { afterRev, beforeRev } from "./rev-spec.js";

const safeInvoke = vi.fn<BackendCall>();
vi.mock("./invoke.js", async (importActual) => ({
	...(await importActual<typeof import("./invoke.js")>()),
	safeInvoke: (cmd: CommandName, args: Record<string, unknown>) =>
		safeInvoke(cmd, args),
}));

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
	it("invokes render_markdown_diff with both revs and the whitespace flag", () => {
		safeInvoke.mockResolvedValue({ rows: [], whitespaceOnly: false });
		const before = beforeRev("unstaged", null);
		const after = afterRev("unstaged", "");
		renderMarkdownDiff({
			repoPath: "/repo",
			path: "README.md",
			oldPath: null,
			before,
			after,
			ignoreWhitespace: true,
			contextLines: 3,
		});
		expect(safeInvoke).toHaveBeenCalledWith("render_markdown_diff", {
			path: "/repo",
			assetRepo: "/repo",
			filePath: "README.md",
			oldPath: null,
			beforeRev: before,
			afterRev: after,
			ignoreWhitespace: true,
			contextLines: 3,
		});
	});

	it("sends a renamed file's old path so the before side is read from it", () => {
		safeInvoke.mockResolvedValue({ rows: [], whitespaceOnly: false });
		const before = beforeRev("commit", "p");
		const after = afterRev("commit", "c");
		renderMarkdownDiff({
			repoPath: "/repo",
			path: "docs/new.md",
			oldPath: "docs/old.md",
			before,
			after,
			ignoreWhitespace: false,
			contextLines: 3,
		});
		expect(safeInvoke).toHaveBeenCalledWith(
			"render_markdown_diff",
			expect.objectContaining({
				filePath: "docs/new.md",
				oldPath: "docs/old.md",
			}),
		);
	});
});
