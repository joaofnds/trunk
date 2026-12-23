import { execFileSync } from "node:child_process";
import { withoutDevelopersGit } from "../harness/git-environment.js";
import type { RepoSpec } from "../harness/host-client.js";
import { setup } from "../harness/index.js";
import type { AppDriver } from "./index.js";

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

export const MADE_ELSEWHERE = "Made elsewhere";

/** A commit made in a terminal on that machine. */
export function commitElsewhere(app: AppDriver): void {
	execFileSync("git", ["commit", "--allow-empty", "-m", MADE_ELSEWHERE], {
		cwd: app.repo.path,
		env: withoutDevelopersGit(),
	});
}

export function showsTopic(app: AppDriver): boolean {
	return app.repo.commitRows().includes("Topic one");
}

export async function hideTopic(app: AppDriver): Promise<void> {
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
export async function shownForAWhileOnDelta(): Promise<AppDriver> {
	const app = await setup({ repo: DIVERGED, otherMachines: true });
	await app.openOnDelta("Topic one");
	for (const _ of TIMES_HIDDEN_AND_SHOWN) {
		await hideTopic(app);
		await showTopic(app);
	}

	return app;
}

export async function endItsServer(app: AppDriver): Promise<void> {
	await app.settled();
	await app.endServersOnOtherMachines();
}

export function commitMadeElsewhere(app: AppDriver): Promise<string[]> {
	return app.elapseUntil("the commit made on delta", () => {
		const rows = app.repo.commitRows();

		return rows.includes(MADE_ELSEWHERE) ? rows : null;
	});
}
