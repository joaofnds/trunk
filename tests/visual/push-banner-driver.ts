import type { Locator } from "playwright";
import { wholenessOf } from "./measure-element.js";
import type { Scene } from "./scene.js";
import { SMALLEST_WINDOW } from "./smallest-window.js";

/** The banner a push of a branch with no upstream raises. */
export function unpublishedPush(branch: string): Scene<PushBannerDriver> {
	return async (app, signal) => {
		const { page } = app;
		await app.resize(SMALLEST_WINDOW.width, SMALLEST_WINDOW.height);
		await app.openRepository(
			{
				steps: [
					{ step: "file", path: "shared.txt", content: "one" },
					{ step: "commit", message: "Shared" },
					{ step: "remote", name: "origin" },
					{ step: "branch", name: branch },
					{ step: "checkout", name: branch },
				],
			},
			signal,
		);
		await page
			.getByRole("button", { name: "Push", exact: true })
			.click({ signal });

		const banner = page.getByTestId("push-recovery");
		await banner.waitFor({ signal });
		await app.idle(signal);
		return new PushBannerDriver(banner);
	};
}

class PushBannerDriver {
	readonly words: Locator;

	constructor(private readonly banner: Locator) {
		this.words = banner.getByTestId("push-recovery-text");
	}

	actions() {
		return wholenessOf(this.banner.getByRole("button"));
	}
}
