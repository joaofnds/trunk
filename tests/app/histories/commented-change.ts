import { expect } from "vitest";
import type { RepoSpec } from "../harness/host-client.js";
import type { setup } from "../harness/index.js";
import { waitFor } from "../harness/wait.js";

export const FILE = "src/main.ts";

/** How the panel writes an anchored thread's file reference. */
export const ANCHOR = `${FILE}:L3-L3`;

export const COMMENT = "this line needs a look";

const NUMBERED = Array.from({ length: 24 }, (_, at) => `line ${at + 1}`);

/** One line rewritten near the top: a single hunk, so commenting the hunk with
 *  no line selection is unambiguous. */
export const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: FILE, content: fileOf(NUMBERED) },
		{ step: "commit", message: "Add main" },
		{
			step: "file",
			path: FILE,
			content: fileOf(NUMBERED.with(2, "line 3 CHANGED")),
		},
		{ step: "commit", message: "Change main" },
	],
};

export async function createReviewThread(
	app: Awaited<ReturnType<typeof setup>>,
): Promise<string> {
	await app.repo.open();
	await app.repo.selectCommit("Change main");
	// Read while the graph is still on screen: opening the review panel takes
	// the layout the commit rows live in with it.
	const commit = app.repo.shaOf("Change main");
	await app.repo.openCommitFile(FILE);

	await app.composer.commentOnHunk(0);
	await app.composer.write(COMMENT);
	await app.composer.submit();
	await app.review.openPanel();

	const threads = await waitFor("the review panel's threads", () => {
		const showing = app.threads.locations();
		return showing.length > 0 ? showing : null;
	});
	expect(threads).toEqual([ANCHOR]);
	expect(app.threads.states()).toEqual(["open"]);
	await waitFor("the unresolved review badge", () =>
		app.review.reviewBadgeCount() === 1 ? true : null,
	);

	return commit;
}

function fileOf(rows: string[]): string {
	return `${rows.join("\n")}\n`;
}
