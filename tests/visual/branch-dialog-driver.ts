import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import type { Scene } from "./scene.js";

const ONE_COMMIT: RepoSpec = {
	steps: [
		{ step: "file", path: "base.txt", content: "base" },
		{ step: "commit", message: "base" },
	],
};

export const branchDialog: Scene<BranchDialog> = async (app, signal) => {
	await app.openRepository(ONE_COMMIT, signal);
	const dialog = new BranchDialog(app, signal);
	await dialog.open();

	return dialog;
};

class BranchDialog {
	readonly name: Locator;
	private readonly dialog: Locator;

	constructor(
		private readonly app: AppPage,
		private readonly signal: AbortSignal,
	) {
		this.dialog = app.page.getByRole("dialog", { name: "Create Branch" });
		this.name = this.dialog.getByRole("textbox", { name: "Branch name" });
	}

	async open(): Promise<void> {
		const { signal } = this;
		await this.app.page
			.getByRole("button", { name: "Branch", exact: true })
			.click({ signal });
		await this.name.waitFor({ signal });
	}

	isOpen(): Promise<boolean> {
		return this.dialog.isVisible();
	}

	branch(name: string): Locator {
		return this.app.page.getByTestId("branch-row").filter({ hasText: name });
	}
}
