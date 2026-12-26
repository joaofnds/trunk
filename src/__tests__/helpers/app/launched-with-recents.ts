import type { RecentRepo } from "../../../lib/picker/recent-repos.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import { StartupHarness } from "./startup-harness.js";

export async function launchWithRecents(
	tabs: TabInfo[],
	recents: RecentRepo[],
): Promise<StartupHarness> {
	const app = new StartupHarness(tabs, tabs[0].id);
	app.host.preferences.set("recent_repos", recents);
	await app.launch();

	return app;
}
