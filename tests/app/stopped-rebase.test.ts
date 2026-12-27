import { afterEach, describe, expect, it } from "vitest";
import { visibleFiles } from "./drivers/staging-tree.js";
import { teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import {
	abortBackToMain,
	dropTheThirdCommit,
	openRewrittenFile,
} from "./histories/conflicted-rebase.js";

const FILE = "src/deep/g.txt";

describe("a stopped rebase", () => {
	afterEach(teardown);

	it("gives back the commits from before it when aborted", async () => {
		const app = await openRewrittenFile(FILE, "four");
		const before = app.repo.commitShas();
		await dropTheThirdCommit(app);

		await abortBackToMain(app);

		expect(app.repo.commitShas()).toEqual(before);
	});

	it("starts again after an abort", async () => {
		const app = await openRewrittenFile(FILE, "four");
		await dropTheThirdCommit(app);
		await abortBackToMain(app);

		await dropTheThirdCommit(app);

		expect(app.staging.banner()).toEqual(["Continue Rebase", "Skip", "Abort"]);
	});

	it("lands the resolution of a nested file on Continue", async () => {
		const app = await openRewrittenFile(FILE, "four");
		await dropTheThirdCommit(app);
		await app.staging.switchToTreeView();
		await waitFor("the conflicted file in the tree", () =>
			document.querySelector(`[role="treeitem"][data-path="${FILE}"]`),
		);

		app.repo.writeWorkingTreeFile(FILE, "four");
		await app.staging.markAllResolved();
		await waitFor("the file among the resolved ones", () =>
			visibleFiles("staged").includes(FILE),
		);
		await app.staging.continueRebase();
		await waitFor("the banner to clear", () => !app.staging.banner());
		await app.elapseUntil(
			"the rebased graph",
			() => app.repo.commitRows().length === 3,
		);

		expect(app.repo.commitRows()).toEqual(["G-four", "G-two", "G-one"]);
	});
});
