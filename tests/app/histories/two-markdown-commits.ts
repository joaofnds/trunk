import type { RepoSpec } from "../harness/host-client.js";

/** A paragraph deleted at the top and another added at the bottom, kept content
 *  between them, so neither pairs into a word-level change: the rendered view
 *  must show one whole red block and one whole green one. */
export const EDITED_MARKDOWN: RepoSpec = {
	steps: [
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\ndoomed paragraph\n\n## Section\n\nbody\n",
		},
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\n## Section\n\nbody\n\nfresh paragraph\n",
		},
	],
};

/** Two commits that both touch markdown, so a rendered diff between them is a
 *  commit-to-commit diff: two fixed revs. A second file gives the reader
 *  somewhere else to go without leaving the commit. */
export const TWO_MARKDOWN_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "doc.md", content: "# Title\n\nfirst paragraph\n" },
		{ step: "file", path: "other.md", content: "# Other\n\nother first\n" },
		{ step: "commit", message: "base" },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\nfirst paragraph\n\nsecond paragraph\n",
		},
		{
			step: "file",
			path: "other.md",
			content: "# Other\n\nother first\n\nother second\n",
		},
		{ step: "commit", message: "edit the doc" },
	],
};
