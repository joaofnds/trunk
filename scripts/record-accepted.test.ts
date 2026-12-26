import { describe, expect, it } from "vitest";
import { CaptureFolder } from "./capture-folder.js";

const REASON = "the rails now fade";

describe("record-accepted.sh", () => {
	it("records which captures changed, and why", async () => {
		const folder = await CaptureFolder.holding({
			"gone.txt": "old",
			"moved.txt": "old",
			"same.txt": "old",
		});

		const run = folder.accept({
			reason: REASON,
			rewrites:
				"echo new > moved.txt && echo new > added.txt && rm gone.txt && printf old > same.txt",
		});

		expect(run.status).toBe(0);
		await expect(folder.recorded()).resolves.toBe(`
## <date>

the rails now fade

Changed goldens:

    captures/added.txt
    captures/gone.txt
    captures/moved.txt
`);
	});

	it("records what a run had rewritten when it failed, and fails with it", async () => {
		const folder = await CaptureFolder.holding({
			"first.txt": "old",
			"second.txt": "old",
		});

		const run = folder.accept({
			reason: REASON,
			rewrites: "echo new > first.txt && exit 3",
		});

		expect(run.status).toBe(3);
		await expect(folder.recorded()).resolves.toBe(`
## <date>

the rails now fade

The accepting run failed part way, so these are only the goldens it reached.

Changed goldens:

    captures/first.txt
`);
	});

	it.each([
		{ ends: "ends well", rewrites: "true", status: 0 },
		{ ends: "fails", rewrites: "exit 3", status: 3 },
	])(
		"records nothing when a run that changes nothing $ends",
		async ({ rewrites, status }) => {
			const folder = await CaptureFolder.holding({ "same.txt": "old" });

			const run = folder.accept({ reason: REASON, rewrites });

			expect(run.status).toBe(status);
			await expect(folder.recorded()).resolves.toBe("");
		},
	);
});
