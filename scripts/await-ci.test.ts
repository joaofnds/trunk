import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { FakeGh } from "./fake-gh.js";

const SCRIPT = join(import.meta.dirname, "await-ci.sh");
const COMMIT = "c".repeat(40);
const NO_PAUSE = "0";

describe("await-ci.sh", () => {
	it("passes a commit whose CI succeeded", async () => {
		const gh = await FakeGh.answering("completed success");

		const run = gh.run(SCRIPT, COMMIT, NO_PAUSE);

		expect(run.status).toBe(0);
	});

	it.each(["failure", "cancelled", "timed_out", ""])(
		"refuses a commit whose CI ended as %j",
		async (conclusion) => {
			const gh = await FakeGh.answering(`completed ${conclusion}`);

			const run = gh.run(SCRIPT, COMMIT, NO_PAUSE);

			expect(run.status).toBe(1);
		},
	);

	it("waits for a run that has not started, then for it to end", async () => {
		const gh = await FakeGh.answering(
			"",
			"queued ",
			"in_progress ",
			"completed success",
		);

		const run = gh.run(SCRIPT, COMMIT, NO_PAUSE);

		expect(run.status).toBe(0);
		expect(run.stdout.trim().split("\n")).toEqual([
			"CI has no run yet",
			"CI is queued",
			"CI is in_progress",
			"CI succeeded",
		]);
	});
});
