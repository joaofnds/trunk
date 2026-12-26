import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import { aTab } from "./shown-tab-strip.js";

export function checkoutsOf(name: string, paths: readonly string[]): TabInfo[] {
	return paths.map((repoPath) => aTab(repoPath, { repoName: name, repoPath }));
}
