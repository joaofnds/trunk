import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import { chooseItem } from "./more-menu.js";
import type { Scene } from "./scene.js";

const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "base.txt", content: "base\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "base.txt", content: "change\n" },
		{ step: "commit", message: "change" },
	],
};

interface RebaseEditorParts {
	readonly title: Locator;
	readonly columnName: Locator;
	readonly reset: Locator;
	readonly start: Locator;
}

export function rebaseEditor(): Scene<RebaseEditorParts> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(1200, 800);
		await app.openRepository(TWO_COMMITS, signal);
		await page
			.getByRole("option")
			.filter({ hasText: "change" })
			.last()
			.click({ button: "right", signal });
		await chooseItem(page, "Interactive Rebase…", signal);

		const start = page.getByRole("button", { name: "Start Rebase" });
		await start.waitFor({ signal });

		return {
			title: page.getByText("Interactive Rebase", { exact: true }),
			columnName: page.getByText("Action", { exact: true }),
			reset: page.getByRole("button", { name: "Reset" }),
			start,
		};
	};
}
