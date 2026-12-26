import { execFile } from "node:child_process";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { RefusingInstance } from "./refusing-instance.js";

interface Ended {
	readonly code: number | string | null | undefined;
	readonly stderr: string;
}

function drive(dir: string, ...words: readonly string[]): Promise<Ended> {
	return new Promise((ended) => {
		execFile(
			"bun",
			["scripts/drive/drive.ts", ...words],
			{ env: { ...process.env, TRUNK_DRIVE_DIR: dir } },
			(error, _stdout, stderr) => ended({ code: error?.code, stderr }),
		);
	});
}

describe("drive.ts", () => {
	describe("when the instance refuses the request", () => {
		let instance: RefusingInstance;

		beforeEach(async () => {
			instance = new RefusingInstance("no dialog shows \u001b[2J");
			await instance.listen();
		});
		afterEach(() => instance.close());

		it("prints the reason alone, with its escapes written out, and fails", async () => {
			const ended = await drive(instance.dir, "alert");

			expect(ended).toEqual({
				code: 1,
				stderr: "no dialog shows \\u001b[2J\n",
			});
		});
	});

	it("prints what each verb takes when it is given none", async () => {
		const ended = await drive("/nowhere");

		expect(ended.code).toBe(2);
		expect(ended.stderr).toContain("\n  launch <binary> <repository>\n");
		expect(ended.stderr).toContain("\n  quit\n");
	});

	it("refuses to launch without a repository to open", async () => {
		const ended = await drive("/nowhere", "launch", "trunk-drive");

		expect(ended).toEqual({
			code: 2,
			stderr:
				"launch takes 2 arguments and got 1; quote a name or text that holds spaces\n",
		});
	});

	it("fails with a code of its own when a command has words left over", async () => {
		const ended = await drive("/nowhere", "alert", "now");

		expect(ended).toEqual({
			code: 2,
			stderr:
				"alert takes 0 arguments and got 1; quote a name or text that holds spaces\n",
		});
	});
});
