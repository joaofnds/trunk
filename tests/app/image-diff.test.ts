import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { blobId } from "./harness/blob-id.js";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

/** A NUL byte is what makes git call a file binary, so each version carries
 *  one. The picture grows from 6 bytes to 8 on disk, and an archive beside it
 *  changes too, so one repository holds an image and a binary that is not. */
const EDITED_BINARIES: RepoSpec = {
	steps: [
		{ step: "file", path: "logo.png", content: "PNG\u0000ab" },
		{ step: "file", path: "bundle.zip", content: "PK\u0000\u0001" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "logo.png", content: "PNG\u0000abcd" },
		{ step: "file", path: "bundle.zip", content: "PK\u0000\u0001\u0002" },
	],
};

describe("the diff of a binary file", () => {
	afterEach(teardown);

	it("shows an edited image before and after, with each side's size", async () => {
		const app = await setup({ repo: EDITED_BINARIES });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("logo.png");

		await waitFor(
			"both sides of the image",
			() => app.diffPane.imageSides().length === 2,
		);
		const sides = app.diffPane.imageSides();

		expect(sides.map(({ caption }) => caption)).toEqual([
			"Before 6 bytes",
			"After 8 bytes",
		]);
		expect(sides[0]?.src).toMatch(/[?&]rev=index&path=logo\.png(&|$)/);
		expect(sides[1]?.src).toMatch(/[?&]rev=working-tree&path=logo\.png(&|$)/);
		await expect(app.imageAtRaw(sides[1]?.src ?? "")).resolves.toEqual({
			status: 200,
			headers: {
				"content-type": "image/png",
				"x-content-type-options": "nosniff",
				"content-security-policy": "script-src 'none'; sandbox",
			},
			bytes: Array.from(Buffer.from("PNG\u0000abcd")),
		});
	});

	it("reads the image again after it changes on disk", async () => {
		const app = await setup({ repo: EDITED_BINARIES });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("logo.png");
		const first = await waitFor(
			"the image's after side",
			() => app.diffPane.imageSides()[1],
		);

		writeFileSync(join(app.repo.path, "logo.png"), "PNG\u0000abcdefgh");
		await app.events.externalChange(app.repo.path);

		await waitFor(
			"the after side read again",
			() => app.diffPane.imageSides()[1]?.caption === "After 12 bytes",
		);
		const refreshed = app.diffPane.imageSides()[1];
		expect(refreshed.src).not.toBe(first.src);
	});

	it("shows the staged picture once the image is staged, never the copy the index held before", async () => {
		const app = await setup({ repo: EDITED_BINARIES });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("logo.png");
		const indexBefore = await waitFor(
			"the unstaged image's index side",
			() => app.diffPane.imageSides()[0],
		);

		await app.staging.stageFile("logo.png");
		await app.staging.openStagedFile("logo.png");

		await waitFor("the staged image's index side", () =>
			app.diffPane.imageSides()[1]?.src.includes("rev=index"),
		);
		const staged = app.diffPane.imageSides()[1];
		expect(indexBefore.src).toContain(`&v=${blobId("PNG\u0000ab")}`);
		expect(staged.src).toContain(`&v=${blobId("PNG\u0000abcd")}`);
	});

	it("names the size on each side of a binary file it cannot picture", async () => {
		const app = await setup({ repo: EDITED_BINARIES });
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile("bundle.zip");

		await expect(
			waitFor("the binary notice", () => app.diffPane.fileNotice()),
		).resolves.toEqual({
			title: "Binary file changed",
			text: "Its size went from 4 bytes to 5 bytes.",
		});
		expect(app.diffPane.imageSides()).toEqual([]);
	});
});
