import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** Bytes that are no text and hold a newline, as a picture's do: the first
 *  eight of every PNG, then a NUL, which is what makes git call a file binary. */
const AS_COMMITTED = [
	0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x01,
];

const WRITTEN_SINCE = [
	0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x02, 0xff,
];

/** A commit that adds an image, then other bytes written over it that no
 *  commit holds. The bytes tell which of the two a side of the diff read. */
const AN_IMAGE_REPLACED_SINCE_ITS_COMMIT: RepoSpec = {
	steps: [
		{ step: "binaryFile", path: "logo.png", bytes: AS_COMMITTED },
		{ step: "commit", message: "First" },
		{ step: "binaryFile", path: "logo.png", bytes: WRITTEN_SINCE },
	],
};

describe("the diff of an image in a repository on another machine", () => {
	afterEach(teardown);

	// No tab has the repository open as one on this machine, where the stand-in
	// keeps it too: an address this Trunk could read for itself would pass
	// without the server.
	it("shows an image changed since its commit, before and after", async () => {
		const app = await setup({
			repo: AN_IMAGE_REPLACED_SINCE_ITS_COMMIT,
			otherMachines: true,
		});
		await app.openOnDelta("First");
		await app.staging.open();
		await app.staging.openFile("logo.png");
		const sides = await waitFor("both sides of the image", () => {
			const shown = app.diffPane.imageSides();
			return shown.length === 2 ? shown : null;
		});

		const shown = await Promise.all(sides.map(({ src }) => app.imageAt(src)));

		expect(shown).toEqual([
			{ mime: "image/png", bytes: AS_COMMITTED },
			{ mime: "image/png", bytes: WRITTEN_SINCE },
		]);
	});
});
