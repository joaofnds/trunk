import { afterEach, describe, expect, it } from "vitest";
import {
	fetchFallsDue,
	openedInFront,
	repositoryReads,
} from "./drivers/automatic-fetch.js";
import { type RepoSpec, teardown } from "./harness/index.js";

const PUSHED: RepoSpec["steps"] = [
	{ step: "file", path: "readme", content: "hello" },
	{ step: "commit", message: "Initial" },
	{ step: "remote", name: "origin" },
	{ step: "push", remote: "origin", branch: "main" },
];

const PUSHED_TO_ELSEWHERE: RepoSpec["steps"] = [
	...PUSHED,
	{
		step: "remoteCommit",
		remote: "origin",
		branch: "main",
		path: "readme",
		content: "remote edit",
		message: "Remote update",
	},
];

describe("an automatic fetch", () => {
	afterEach(teardown);

	it("shows a commit pushed from elsewhere", async () => {
		const app = await openedInFront(PUSHED_TO_ELSEWHERE);

		await fetchFallsDue(app);

		expect(app.repo.commitRows()).toContain("Remote update");
	});

	it("reads no working tree for a commit pushed from elsewhere", async () => {
		const app = await openedInFront(PUSHED_TO_ELSEWHERE);
		const before = repositoryReads(app);

		await fetchFallsDue(app);

		expect(repositoryReads(app)).toEqual(before);
	});

	it("reads nothing again when the remote has not changed", async () => {
		const app = await openedInFront(PUSHED);
		const before = repositoryReads(app);

		await fetchFallsDue(app);

		expect(repositoryReads(app)).toEqual(before);
	});
});
