import type { ClosedGroup } from "../../../src/lib/tabs/tab-strip.js";
import type { PersistedTab } from "../../../src/lib/tabs/tab-types.js";
import { setup } from "../harness/index.js";
import type { AppDriver } from "./index.js";
import { seedRepositories } from "./saved-tabs.js";

export const closedWork = (
	...tabs: PersistedTab[]
): ClosedGroup<PersistedTab> => ({
	id: "work",
	name: "work",
	color: 2,
	after: "first",
	tabs,
});

export async function threeRepositories() {
	const app = await setup();
	await app.settled();
	const tab = await seedRepositories(app, ["First", "Second", "Third"]);
	return { app, tab };
}

/** A saved tab on a repository that is not there. */
export function missing(app: AppDriver, repoName: string): PersistedTab {
	return {
		id: repoName.toLowerCase(),
		repoPath: `${app.home}/${repoName}`,
		repoName,
	};
}
