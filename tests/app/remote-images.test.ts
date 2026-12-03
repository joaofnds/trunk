import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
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

/** A commit that adds an image and a Markdown file showing it beside one the
 *  repository does not hold, then other bytes written over the image that no
 *  commit holds. The bytes tell which of the two a view read. */
const AN_IMAGE_REPLACED_SINCE_ITS_COMMIT: RepoSpec = {
	steps: [
		{ step: "binaryFile", path: "logo.png", bytes: AS_COMMITTED },
		{
			step: "file",
			path: "doc.md",
			content: "# Title\n\n![logo](logo.png)\n\n![gone](gone.png)\n",
		},
		{ step: "commit", message: "First" },
		{ step: "binaryFile", path: "logo.png", bytes: WRITTEN_SINCE },
	],
};

/** The application with that repository on delta open in its tab. No tab has
 *  it open as a repository on this machine, where the stand-in keeps it too. */
async function showingItOnDelta(): Promise<AppDriver> {
	const app = await setup({
		repo: AN_IMAGE_REPLACED_SINCE_ITS_COMMIT,
		otherMachines: true,
	});
	await app.openByName(`ssh://delta${app.repo.path}`);
	await app.elapseUntil("the commits of the repository on delta", () =>
		app.repo.commitRows().includes("First") ? true : null,
	);

	return app;
}

describe("the images of a repository on another machine", () => {
	afterEach(teardown);

	it("shows an image changed since its commit, before and after", async () => {
		const app = await showingItOnDelta();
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

	it("answers each image a Markdown file refers to from its commit, and one the commit does not hold as not found", async () => {
		const app = await showingItOnDelta();
		await app.repo.selectCommit("First");
		await app.repo.openCommitFile("doc.md");
		await app.diffPane.showRendered();
		const images = await waitFor("the images in the rendered file", () => {
			const shown = app.diffPane.renderedImages();
			return shown.length === 2 ? shown : null;
		});

		const served = await Promise.all(images.map((src) => app.imageAtRaw(src)));

		expect(served.map(({ status, bytes }) => ({ status, bytes }))).toEqual([
			{ status: 200, bytes: AS_COMMITTED },
			{ status: 404, bytes: [] },
		]);
	});
});
