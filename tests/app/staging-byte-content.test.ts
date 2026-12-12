import { afterEach, describe, expect, it } from "vitest";
import { setup, teardown } from "./harness/index.js";

describe("staging a hunk with non-UTF-8 text", () => {
	afterEach(teardown);

	it("stages the unchanged bytes behind a replacement character", async () => {
		const path = "notes.txt";
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path, content: "old\n" },
					{ step: "commit", message: "Add notes" },
					{ step: "binaryFile", path, bytes: [99, 97, 102, 0xe9, 10] },
				],
			},
		});
		await app.repo.open();
		await app.staging.open();
		await app.staging.openFile(path);
		await app.settled();

		await app.staging.stageHunk(0);
		await app.settled();

		expect(app.staging.stagedFiles()).toEqual(["M notes.txt"]);
		expect(app.staging.unstagedFiles()).toEqual([]);
	});
});
