import type { AppDriver } from "./index.js";

export async function commitsShownIn(
	app: AppDriver,
	tab: string,
): Promise<string[]> {
	await app.elapseUntil(
		`the commits of ${tab}`,
		() => app.tabNames().includes(tab) && app.repo.commitRows().length > 0,
	);

	return app.repo.commitRows();
}

export async function showsItsCommits(app: AppDriver): Promise<void> {
	await app.elapseUntil("the commits of the repository on delta", () =>
		app.repo.commitRows().includes("First"),
	);
}
