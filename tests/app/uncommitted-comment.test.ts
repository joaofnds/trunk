import { afterEach, describe, expect, it } from "vitest";
import { git } from "./harness/git.js";
import { setup, teardown } from "./harness/index.js";
import { waitForSome } from "./harness/wait.js";
import { EDITED_LINE } from "./histories/edited-line.js";

describe("a comment on uncommitted work", () => {
	afterEach(teardown);

	it("keeps its anchor commit through git gc", async () => {
		const app = await setup({ repo: EDITED_LINE });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("a.txt");

		await waitForSome("the unstaged diff", () => app.staging.addedLines());

		await app.composer.commentOnHunk(0);
		await app.composer.write("this line needs a look");
		await app.composer.submit();

		const pinned = () =>
			git(app.repo.path, ["show-ref"])
				.split("\n")
				.filter((l) => l.includes("review-snapshots"))
				.map((l) => l.split(" ")[0]);

		const anchors = await waitForSome("the snapshot pin", () => pinned());
		expect(anchors).toHaveLength(1);
		const anchor = anchors[0];

		git(app.repo.path, ["reflog", "expire", "--expire=now", "--all"]);
		git(app.repo.path, ["gc", "--prune=now", "--aggressive"]);

		expect(git(app.repo.path, ["cat-file", "-t", anchor])).toBe("commit\n");
	});
});
