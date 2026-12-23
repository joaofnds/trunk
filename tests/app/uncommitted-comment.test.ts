import { afterEach, describe, expect, it } from "vitest";
import { git } from "./harness/git.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** One committed file carrying an uncommitted edit: commenting on that edit is
 *  what anchors a thread to a working-tree snapshot. */
const EDITED: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "one\ntwo\nthree\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "a.txt", content: "one\nEDITED\nthree\n" },
	],
};

describe("a comment on uncommitted work", () => {
	afterEach(teardown);

	it("keeps its anchor commit through git gc", async () => {
		const app = await setup({ repo: EDITED });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("a.txt");

		await waitFor("the unstaged diff", () => {
			const lines = app.staging.addedLines();
			return lines.length > 0 ? lines : null;
		});

		await app.composer.commentOnHunk(0);
		await app.composer.write("this line needs a look");
		await app.composer.submit();

		const pinned = () =>
			git(app.repo.path, ["show-ref"])
				.split("\n")
				.filter((l) => l.includes("review-snapshots"))
				.map((l) => l.split(" ")[0]);

		const anchors = await waitFor("the snapshot pin", () => {
			const refs = pinned();
			return refs.length > 0 ? refs : null;
		});
		expect(anchors).toHaveLength(1);
		const anchor = anchors[0];

		// The claim the whole design rests on: gc must not collect it.
		git(app.repo.path, ["reflog", "expire", "--expire=now", "--all"]);
		git(app.repo.path, ["gc", "--prune=now", "--aggressive"]);

		expect(git(app.repo.path, ["cat-file", "-t", anchor])).toBe("commit\n");
	});
});
