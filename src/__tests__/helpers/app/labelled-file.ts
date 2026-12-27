import type { FileStatus } from "../../../lib/command-replies.js";
import type { TabInfo } from "../../../lib/tabs/tab-info.js";
import { StartupHarness } from "./startup-harness.js";

export function appWithChangedFile(
	tabs: TabInfo[],
	file: FileStatus,
): StartupHarness {
	const app = new StartupHarness(tabs, tabs[0].id);
	app.host.seedResponse("get_status", {
		staged: [],
		unstaged: [file],
		conflicted: [],
	});

	return app;
}

export function pathReading(path: string) {
	return (_: string, element: Element | null): boolean =>
		element?.getAttribute("data-testid") === "path-full" &&
		element.textContent === path;
}
