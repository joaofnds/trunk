import type { AppDriver } from "./index.js";

export function commitsShownIn(app: AppDriver, tab: string): Promise<string[]> {
	return app.elapseUntil(`the commits of ${tab}`, () => {
		const rows = app.repo.commitRows();
		return app.tabNames().includes(tab) && rows.length > 0 ? rows : null;
	});
}

export function showsItsCommits(app: AppDriver): Promise<true> {
	return app.elapseUntil("the commits of the repository on delta", () =>
		app.repo.commitRows().includes("First") ? true : null,
	);
}
