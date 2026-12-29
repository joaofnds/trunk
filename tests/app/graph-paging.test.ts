import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

/** An effect whose guard returns before it reads any reactive state records no
 *  dependencies, so the paging stops for good. Only the assembled application
 *  reproduces it: under a component test the page resolves before the list
 *  appends. */
const PAGE = 200;
const DEPTH = 2 * PAGE + 50;

/** Short enough that the list virtualizes, so scrolling is what reaches the end
 *  of the loaded rows rather than the whole history being on screen at once. */
const VIEWPORT_HEIGHT = 600;

const DEEP_HISTORY: RepoSpec = {
	steps: Array.from({ length: DEPTH }, (_, index) => ({
		step: "commit" as const,
		message: `commit ${index}`,
	})),
};

describe("paging the commit graph by scrolling", () => {
	afterEach(teardown);

	it("reaches the initial commit in a history several pages deep", async () => {
		const app = await setup({
			repo: DEEP_HISTORY,
			viewportHeight: VIEWPORT_HEIGHT,
		});
		await app.repo.open();

		await app.scrollToOldest();

		expect(app.repo.loadedDepth()).toBe(DEPTH);
	}, 60_000);
});
