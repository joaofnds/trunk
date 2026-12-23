import { afterEach, describe, expect, it } from "vitest";
import { commitElsewhere, MADE_ELSEWHERE } from "./drivers/commit-elsewhere.js";
import {
	commitMadeElsewhere,
	endItsServer,
	hideTopic,
	shownForAWhileOnDelta,
} from "./drivers/replaced-server.js";
import { teardown } from "./harness/index.js";

describe("the graph of a repository whose server was replaced", () => {
	afterEach(teardown);

	it("counts the commits a search matches afterwards", async () => {
		const app = await shownForAWhileOnDelta();
		await app.branches.create("spare");
		await app.elapseUntil("the branch the tab made", () =>
			app.branches.lists("spare") ? true : null,
		);
		await endItsServer(app);
		await app.repo.selectCommit("Main one");
		await app.events.searchToggle();

		await app.search.query("one");

		await expect(
			app.elapseUntil("the match count", () => {
				const count = app.search.matchCount();

				return count?.includes(" of ") ? count : null;
			}),
		).resolves.toBe("1 of 2");
	});

	it("keeps a hidden branch out of the graph its new server answers with", async () => {
		const app = await shownForAWhileOnDelta();
		await hideTopic(app);
		await endItsServer(app);
		commitElsewhere(app);

		await app.repo.selectCommit("Main one");

		await expect(commitMadeElsewhere(app)).resolves.toEqual([
			MADE_ELSEWHERE,
			"Main one",
			"Base",
		]);
	});

	it("keeps the selected commit selected", async () => {
		const app = await shownForAWhileOnDelta();
		await app.repo.selectCommit("Base");
		await endItsServer(app);
		commitElsewhere(app);

		await app.repo.openCommitFile("base.txt");

		await commitMadeElsewhere(app);
		expect(app.repo.selectedCommitSummary()).toBe("Base");
	});
});
