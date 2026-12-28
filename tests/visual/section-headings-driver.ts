import type { Locator } from "playwright";
import type { RepoSpec } from "../app/harness/host-client.js";
import type { AppPage } from "./app-page.js";
import { centerOf } from "./measure-element.js";
import type { Scene } from "./scene.js";

/** Two windows of this width stand side by side on a 14-inch MacBook Pro. */
const HALF_A_SCREEN = { width: 756, height: 900 };

const TWO_BRANCHES_AND_CHANGES: RepoSpec = {
	steps: [
		{ step: "file", path: "shared.txt", content: "one" },
		{ step: "commit", message: "Shared" },
		{ step: "branch", name: "topic" },
		{ step: "file", path: "shared.txt", content: "two" },
	],
};

export const headingsInHalfAScreen: Scene<SectionHeadingsDriver> = async (
	app,
	signal,
) => {
	await app.resize(HALF_A_SCREEN.width, HALF_A_SCREEN.height);
	await app.openRepository(TWO_BRANCHES_AND_CHANGES, signal);
	await app.idle(signal);

	return new SectionHeadingsDriver(app);
};

interface Heading {
	readonly title: Locator;
	readonly action: Locator;
}

class SectionHeadingsDriver {
	readonly branches: Heading;
	readonly unstaged: Heading;

	constructor({ page }: AppPage) {
		this.branches = {
			title: page.getByRole("button", { name: /^Local/ }),
			action: page.getByRole("button", { name: "Hide all Local refs" }),
		};
		this.unstaged = {
			title: page.getByRole("button", { name: /^Unstaged/ }),
			action: page.getByRole("button", { name: "Stage All" }),
		};
	}

	async actionIsBelowTitle({ title, action }: Heading): Promise<boolean> {
		const titleCenter = await centerOf(title);
		const actionCenter = await centerOf(action);

		return actionCenter.y - titleCenter.y > 1;
	}
}
