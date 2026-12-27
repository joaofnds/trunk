import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import { git } from "./harness/git.js";
import { setup, teardown } from "./harness/index.js";
import {
	listingTheReformat,
	REFORMATTED,
} from "./histories/reformatted-file.js";

describe("a line credited to a reformat, in a file that stays open", () => {
	let app: AppDriver;

	beforeEach(async () => {
		app = await setup({ repo: REFORMATTED });
		await app.repo.open();
		await app.review.openPanel();
		await app.openTrackedFile("retry.ts");
		expect(await app.fileHistory.creditedCommitOf("const x = 1;")).toBe(
			"reformat",
		);
	});

	afterEach(teardown);

	it("passes its credit back once an ignore list names the reformat", async () => {
		const list = ".git-blame-ignore-revs";

		app.repo.writeWorkingTreeFile(list, listingTheReformat(app.repo.path));
		await app.events.externalChange(app.repo.path, [list]);
		app.elapse();

		await expect.poll(() => app.fileHistory.creditedCommit()).toBe("add retry");
	});

	it("passes its credit back once the configuration names a list that holds it", async () => {
		app.repo.writeWorkingTreeFile(
			"reformats",
			listingTheReformat(app.repo.path),
		);

		git(app.repo.path, ["config", "blame.ignoreRevsFile", "reformats"]);
		await app.events.externalChange(app.repo.path, [".git/config"]);
		app.elapse();

		await expect.poll(() => app.fileHistory.creditedCommit()).toBe("add retry");
	});
});
