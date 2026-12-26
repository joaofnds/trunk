import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { RefusingInstance } from "./refusing-instance.js";
import { runDrive } from "./run-drive.js";

describe("drive.ts", () => {
	describe("when the instance refuses the request", () => {
		let instance: RefusingInstance;

		beforeEach(async () => {
			instance = new RefusingInstance("no dialog shows \u001b[2J");
			await instance.listen();
		});
		afterEach(() => instance.close());

		it("prints the reason alone, with its escapes written out, and fails", async () => {
			const ended = await runDrive(instance.dir, "alert");

			expect(ended).toEqual({
				code: 1,
				stderr: "no dialog shows \\u001b[2J\n",
			});
		});
	});

	it("prints what each verb takes when it is given none", async () => {
		const ended = await runDrive("/nowhere");

		expect(ended.code).toBe(2);
		expect(ended.stderr).toContain("\n  launch <binary> <repository>\n");
		expect(ended.stderr).toContain("\n  quit\n");
	});

	it("refuses to launch without a repository to open", async () => {
		const ended = await runDrive("/nowhere", "launch", "trunk-drive");

		expect(ended).toEqual({
			code: 2,
			stderr:
				"launch takes 2 arguments and got 1; quote a name or text that holds spaces\n",
		});
	});

	it("asks for the command to invoke", async () => {
		const ended = await runDrive("/nowhere", "invoke");

		expect(ended).toEqual({
			code: 2,
			stderr: "invoke takes more than 0 arguments\n",
		});
	});

	it("fails with a code of its own when a command has words left over", async () => {
		const ended = await runDrive("/nowhere", "alert", "now");

		expect(ended).toEqual({
			code: 2,
			stderr:
				"alert takes 0 arguments and got 1; quote a name or text that holds spaces\n",
		});
	});
});
