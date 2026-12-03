import { execFileSync } from "node:child_process";
import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

/** A branch carrying a commit `main` does not reach, so hiding it takes that
 *  commit out of the graph. */
const DIVERGED: RepoSpec = {
	steps: [
		{ step: "file", path: "base.txt", content: "base" },
		{ step: "commit", message: "Base" },
		{ step: "branch", name: "topic" },
		{ step: "checkout", name: "topic" },
		{ step: "file", path: "t.txt", content: "t" },
		{ step: "commit", message: "Topic one" },
		{ step: "checkout", name: "main" },
		{ step: "file", path: "m.txt", content: "m" },
		{ step: "commit", message: "Main one" },
	],
};

const MADE_ELSEWHERE = "Made elsewhere";

/** A commit made in a terminal on that machine. */
function commitElsewhere(app: AppDriver): void {
	execFileSync("git", ["commit", "--allow-empty", "-m", MADE_ELSEWHERE], {
		cwd: app.repo.path,
		env: { ...process.env, GIT_CONFIG_GLOBAL: "/dev/null" },
	});
}

function showsTopic(app: AppDriver): boolean {
	return app.repo.commitRows().includes("Topic one");
}

async function hideTopic(app: AppDriver): Promise<void> {
	await app.branches.toggleVisibility("topic");
	await app.elapseUntil("the topic commit to leave the graph", () =>
		showsTopic(app) ? null : true,
	);
}

async function showTopic(app: AppDriver): Promise<void> {
	await app.branches.toggleVisibility("topic");
	await app.elapseUntil("the topic commit to come back", () =>
		showsTopic(app) ? true : null,
	);
}

/** How often the tab hides the topic branch and shows it again before its
 *  server ends. A server numbers the graphs it answers with from its own start,
 *  and each of these is one more, so the server that answered them has numbered
 *  far more than the one replacing it will have when a test looks. */
const TIMES_HIDDEN_AND_SHOWN = [1, 2, 3, 4];

/** The application showing that repository on delta, whose server has answered
 *  for a while. */
async function shownForAWhileOnDelta(): Promise<AppDriver> {
	const app = await setup({ repo: DIVERGED, otherMachines: true });
	await app.openByName(`ssh://delta${app.repo.path}`);
	await app.elapseUntil("the commits of the repository on delta", () =>
		showsTopic(app) ? true : null,
	);
	for (const _ of TIMES_HIDDEN_AND_SHOWN) {
		await hideTopic(app);
		await showTopic(app);
	}

	return app;
}

async function endItsServer(app: AppDriver): Promise<void> {
	await app.settled();
	await app.endServersOnOtherMachines();
}

function commitMadeElsewhere(app: AppDriver): Promise<string[]> {
	return app.elapseUntil("the commit made on delta", () => {
		const rows = app.repo.commitRows();

		return rows.includes(MADE_ELSEWHERE) ? rows : null;
	});
}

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
