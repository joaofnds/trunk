import { afterEach, describe, expect, it } from "vitest";
import { bodyToggle, commitBody } from "./drivers/commit-body.js";
import {
	scrollsVertically,
	verticalScrollersAround,
} from "./drivers/vertical-scrollers.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";
import { LONG_MESSAGE, openLongCommit } from "./histories/long-commit.js";

describe("a commit body longer than the panel shows", () => {
	afterEach(teardown);

	it("clamps, and the reader can open it and close it again", async () => {
		const app = await openLongCommit();

		expect(commitBody()?.dataset.clamped).toBe("true");
		expect(bodyToggle()?.textContent?.trim()).toBe("Show more");

		bodyToggle()?.click();
		await app.settled();
		expect(commitBody()?.dataset.clamped).toBe("false");
		expect(bodyToggle()?.textContent?.trim()).toBe("Show less");

		bodyToggle()?.click();
		await app.settled();
		expect(commitBody()?.dataset.clamped).toBe("true");
	});

	it("does not add a second vertical scroller in the detail panel", async () => {
		await openLongCommit();

		const shown = await waitFor("the commit body", commitBody);
		expect(verticalScrollersAround(shown)).toHaveLength(1);
		expect(scrollsVertically(shown)).toBe(false);
	});

	it("leaves the file list rendered while the body is clamped", async () => {
		const app = await openLongCommit();

		expect(commitBody()?.dataset.clamped).toBe("true");
		expect(app.commitDetail.files().join(" ")).toContain("second.txt");
	});

	it("offers no control on a commit whose message is only a subject", async () => {
		const app = await setup({ repo: LONG_MESSAGE });
		await app.repo.open();
		await app.repo.selectCommit("short subject");
		await app.settled();

		expect(commitBody()).toBeNull();
		expect(bodyToggle()).toBeNull();
	});

	it("clamps again when the reader moves to another commit", async () => {
		const app = await openLongCommit();

		bodyToggle()?.click();
		await app.settled();
		expect(commitBody()?.dataset.clamped).toBe("false");

		await app.repo.selectCommit("short subject");
		await app.settled();
		await app.repo.selectCommit("long subject");
		await waitFor("the commit body", () => commitBody());
		await app.settled();

		expect(commitBody()?.dataset.clamped).toBe("true");
	});
});
