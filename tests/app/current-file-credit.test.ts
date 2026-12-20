import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";

/** A committed file Git stores with LF endings, which the working tree holds
 *  with CRLF and one line edited. The view shows the bytes on disk, while the
 *  credit reads the file as Git would store it. A view that named its version
 *  by the bytes on disk would have the credit refuse it as changed. */
const EDITED_WITH_CRLF: RepoSpec = {
	steps: [
		{ step: "file", path: ".gitattributes", content: "*.txt text\n" },
		{ step: "file", path: "a.txt", content: "one\ntwo\nthree\n" },
		{ step: "commit", message: "base" },
		{ step: "file", path: "a.txt", content: "one\r\nEDITED\r\nthree\r\n" },
	],
};

describe("the credit of a line the current-file view shows", () => {
	afterEach(teardown);

	it("names the uncommitted edit and who committed the rest", async () => {
		const app = await setup({ repo: EDITED_WITH_CRLF });
		await app.repo.open();
		await app.review.openPanel();
		await app.openTrackedFile("a.txt");

		expect(await app.fileHistory.creditOf("EDITED")).toBe("Unstaged");
		expect(await app.fileHistory.creditOf("one")).toMatch(/^Test User, /);
	});
});
