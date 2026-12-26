import type { RepoSpec } from "../harness/host-client.js";

interface Versions {
	readonly before: string;
	readonly after: string;
}

/** A repository that holds `doc.md` committed one way and edited another. */
export function editedDoc({ before, after }: Versions): RepoSpec {
	return {
		steps: [
			{ step: "file", path: "doc.md", content: `${before}\n` },
			{ step: "commit", message: "base" },
			{ step: "file", path: "doc.md", content: `${after}\n` },
		],
	};
}

const ITEMS = Array.from({ length: 20 }, (_, i) => `- item ${i}`);

export const EDITED_LONG_LIST = editedDoc({
	before: ITEMS.with(10, "- item 10 old").join("\n"),
	after: ITEMS.with(10, "- item 10 new").join("\n"),
});
