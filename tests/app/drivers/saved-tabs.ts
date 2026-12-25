import type { MachineMemory } from "../../../src/lib/tabs/machine-groups.js";
import type { ClosedGroup, TabGroup } from "../../../src/lib/tabs/tab-strip.js";
import type { TabInfo } from "../../../src/lib/tabs/tab-types.js";
import type { RepoSpec } from "../harness/host-client.js";
import { remount, setup } from "../harness/index.js";
import type { AppDriver } from "./index.js";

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

export async function restore(
	names: readonly string[],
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
	readonly open: readonly TabInfo[];
	readonly groups?: readonly TabGroup[];
	readonly closed?: readonly ClosedGroup<TabInfo>[];
	readonly active?: string;
	/** Absent, as in a file written before machines had groups. */
	readonly machines?: MachineMemory;
}

export async function seedRepositories(
	app: AppDriver,
	names: readonly string[],
) {
	const tabs = new Map<string, TabInfo>();
	for (const repoName of names) {
		const repoPath = await app.seedRepo(ONE_COMMIT);
		tabs.set(repoName, { id: repoName.toLowerCase(), repoPath, repoName });
	}
	return (name: string): TabInfo => {
		const tab = tabs.get(name);
		if (tab === undefined) throw new Error(`no repository named ${name}`);

		return tab;
	};
}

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

export function repositoryCommands(app: AppDriver): string[] {
	return app
		.invokes()
		.map(({ cmd }) => cmd)
		.filter((cmd) => /^(open|close|force_close)_repo$/.test(cmd));
}

export async function savedTabs(app: AppDriver) {
	return {
		tabs: await app.readPref<TabInfo[]>("open_tabs"),
		active: await app.readPref<string>("active_tab_id"),
	};
}
