import type { MachineMemory } from "../../../src/lib/tabs/machine-groups.js";
import type { ClosedGroup, TabGroup } from "../../../src/lib/tabs/tab-strip.js";
import type { PersistedTab } from "../../../src/lib/tabs/tab-types.js";
import type { RepoSpec } from "../harness/host-client.js";
import { remount, setup } from "../harness/index.js";
import type { AppDriver } from "./index.js";

/** A group of the second and third tabs. */
export const work: TabGroup = {
	id: "work",
	name: "work",
	color: 2,
	folded: false,
	members: ["second", "third"],
};

export const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "README.md", content: "hello\n" },
		{ step: "commit", message: "Add readme" },
	],
};

/** Restores saved tabs named for their ids, and the groups saved with them. */
export async function restore(
	names: string[],
	groups: readonly TabGroup[] = [],
	active = names[0],
) {
	const app = await setup();
	await app.settled();
	await app.seedPref(
		"open_tabs",
		names.map((repoName) => ({
			id: repoName.toLowerCase(),
			repoPath: null,
			repoName,
		})),
	);
	await app.seedPref("tab_groups", { groups });
	await app.seedPref("active_tab_id", active.toLowerCase());
	await remount();
	await app.settled();
	return app;
}

interface Session {
	readonly open: readonly PersistedTab[];
	readonly groups?: readonly TabGroup[];
	readonly closed?: readonly ClosedGroup<PersistedTab>[];
	readonly active?: string;
	/** Absent, as in a file written before machines had groups. */
	readonly machines?: MachineMemory;
}

/** Seeds a repository for each name and returns the saved tab of each, by
 *  name, its id the name in lowercase. */
export async function seedRepositories(
	app: AppDriver,
	names: readonly string[],
) {
	const tabs = new Map<string, PersistedTab>();
	for (const repoName of names) {
		const repoPath = await app.seedRepo(ONE_COMMIT);
		tabs.set(repoName, { id: repoName.toLowerCase(), repoPath, repoName });
	}
	return (name: string): PersistedTab => {
		const tab = tabs.get(name);
		if (tab === undefined) throw new Error(`no repository named ${name}`);
		return tab;
	};
}

/** Saves the tabs and groups of a session and launches the app on them. */
export async function launch(app: AppDriver, session: Session) {
	await app.seedPref("open_tabs", session.open);
	await app.seedPref("tab_groups", {
		groups: session.groups ?? [],
		closed: session.closed ?? [],
		...(session.machines && { machines: session.machines }),
	});
	await app.seedPref("active_tab_id", session.active ?? session.open[0]?.id);
	await relaunch(app);
}

export async function relaunch(app: AppDriver) {
	await app.settled();
	await remount();
	await app.settled();
}

/** The commands that opened or closed a repository, in order. */
export function repositoryCommands(app: AppDriver): string[] {
	return app
		.invokes()
		.map(({ cmd }) => cmd)
		.filter((cmd) => /^(open|close|force_close)_repo$/.test(cmd));
}

/** The tabs on disk, and which of them is active. */
export async function savedTabs(app: AppDriver) {
	return {
		tabs: await app.readPref<PersistedTab[]>("open_tabs"),
		active: await app.readPref<string>("active_tab_id"),
	};
}
