import { afterEach, describe, expect, it } from "vitest";
import { pressButton } from "./drivers/dom.js";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { isRunning } from "./harness/processes.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "a.txt", content: "a" },
		{ step: "commit", message: "First" },
	],
};

/** Opens `name` the way the user does, through the folder dialog. */
async function choose(app: AppDriver, name: string): Promise<void> {
	await app.settled();
	app.dialog.chooses(name);

	await pressButton("Open Repository");
}

function showsItsCommits(app: AppDriver): Promise<true> {
	return app.elapseUntil("the commits of the repository on delta", () =>
		app.repo.commitRows().includes("First") ? true : null,
	);
}

describe("a repository on another machine", () => {
	afterEach(teardown);

	it("shows its commits when the user opens it by name", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });

		await choose(app, `ssh://delta${app.repo.path}`);

		await expect(showsItsCommits(app)).resolves.toBe(true);
	});

	it("answers again once its server has gone", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		await choose(app, `ssh://delta${app.repo.path}`);
		await showsItsCommits(app);
		await app.settled();
		await app.endServersOnOtherMachines();

		await app.repo.selectCommit("First");

		expect(app.repo.commitFiles()).toEqual(["A a.txt"]);
		expect(app.serversOnOtherMachines()).toHaveLength(2);
	});

	it("fails the open with the reason when the machine cannot be reached", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });

		await choose(app, `ssh://unreachable${app.repo.path}`);

		await expect(
			app.elapseUntil("the open to fail", () => app.failedOpen()),
		).resolves.toBe(
			"Could not connect to unreachable: the connection ended before its server answered",
		);
	});

	it("is served by one process, which ends when the application goes", async () => {
		const app = await setup({ repo: ONE_COMMIT, otherMachines: true });
		await choose(app, `ssh://delta${app.repo.path}`);
		await showsItsCommits(app);
		const servers = app.serversOnOtherMachines();

		await teardown();

		expect(servers).toHaveLength(1);
		expect(servers.filter(isRunning)).toEqual([]);
	});
});
