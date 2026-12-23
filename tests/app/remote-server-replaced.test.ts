import { afterEach, describe, expect, it } from "vitest";
import { commitElsewhere, MADE_ELSEWHERE } from "./drivers/commit-elsewhere.js";
import {
	commitMadeElsewhere,
	endItsServer,
	shownForAWhileOnDelta,
} from "./drivers/replaced-server.js";
import { teardown } from "./harness/index.js";

describe("a repository on another machine whose server was replaced", () => {
	afterEach(teardown);

	it("shows a commit made there while it had no server", async () => {
		const app = await shownForAWhileOnDelta();
		await endItsServer(app);
		commitElsewhere(app);

		await app.repo.selectCommit("Main one");

		await expect(commitMadeElsewhere(app)).resolves.toContain(MADE_ELSEWHERE);
	});

	it("shows a file written there while it had no server", async () => {
		const app = await shownForAWhileOnDelta();
		await endItsServer(app);
		app.repo.writeWorkingTreeFile("new.txt", "new\n");

		await app.repo.selectCommit("Main one");

		await app.elapseUntil("the working tree row", () =>
			app.repo.showsWorkingTreeRow() ? true : null,
		);
		await app.staging.open();
		await expect(
			app.elapseUntil("the file written on delta", () =>
				app.staging.unstagedFiles().length > 0
					? app.staging.unstagedFiles()
					: null,
			),
		).resolves.toEqual(["A new.txt"]);
	});

	it("shows a commit made there afterwards", async () => {
		const app = await shownForAWhileOnDelta();
		await endItsServer(app);
		await app.repo.selectCommit("Main one");

		commitElsewhere(app);

		await expect(commitMadeElsewhere(app)).resolves.toContain(MADE_ELSEWHERE);
	});
});
