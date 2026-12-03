import { afterEach, describe, expect, it } from "vitest";
import type { AppDriver } from "./drivers/index.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

function png(base64: string): number[] {
	return [...Buffer.from(base64, "base64")];
}

/** A grey PNG two pixels wide and three high. */
const TWO_BY_THREE = png(
	"iVBORw0KGgoAAAANSUhEUgAAAAIAAAADCAAAAACcgYFdAAAADUlEQVR42mNoaGAAIwANiQMB6UHnOwAAAABJRU5ErkJggg==",
);

/** A grey PNG four pixels wide and five high. */
const FOUR_BY_FIVE = png(
	"iVBORw0KGgoAAAANSUhEUgAAAAQAAAAFCAAAAABHxhIHAAAADklEQVR42mNoAAIGLAQAfRkKAQwlGyoAAAAASUVORK5CYII=",
);

/** A commit that adds an image and a Markdown file showing it, then a larger
 *  image written over it that no commit holds. The two sizes tell which of
 *  the two a view read. */
const AN_IMAGE_REPLACED_SINCE_ITS_COMMIT: RepoSpec = {
	steps: [
		{ step: "binaryFile", path: "logo.png", bytes: TWO_BY_THREE },
		{ step: "file", path: "doc.md", content: "# Title\n\n![logo](logo.png)\n" },
		{ step: "commit", message: "First" },
		{ step: "binaryFile", path: "logo.png", bytes: FOUR_BY_FIVE },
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
			{ mime: "image/png", width: 2, height: 3 },
			{ mime: "image/png", width: 4, height: 5 },
		]);
	});

	it("shows the image a Markdown file refers to, as its commit holds it", async () => {
		const app = await showingItOnDelta();
		await app.repo.selectCommit("First");
		await app.repo.openCommitFile("doc.md");
		await app.diffPane.showRendered();
		const images = await waitFor("the image in the rendered file", () => {
			const shown = app.diffPane.renderedImages();
			return shown.length > 0 ? shown : null;
		});

		const shown = await Promise.all(images.map((src) => app.imageAt(src)));

		expect(shown).toEqual([{ mime: "image/png", width: 2, height: 3 }]);
	});
});
