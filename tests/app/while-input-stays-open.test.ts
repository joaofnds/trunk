import { type ChildProcessWithoutNullStreams, spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { isRunning } from "./harness/processes.js";
import { waitFor } from "./harness/wait.js";

const SCRIPT = "tests/support/while-input-stays-open";
/** Says which process it is, then runs until it is told to end. */
const WAITS = ["sh", "-c", "echo $$; exec sleep 600"];

describe("while-input-stays-open", () => {
	let runner: ChildProcessWithoutNullStreams;
	let command: number;

	beforeEach(async () => {
		runner = spawn(SCRIPT, WAITS);
		const [line] = await once(
			createInterface({ input: runner.stdout }),
			"line",
		);
		command = Number(line);
	});

	afterEach(() => {
		runner.stdin.destroy();
	});

	it("runs the command while its input is open", () => {
		expect(isRunning(command)).toBe(true);
	});

	it("ends the command once its input closes", async () => {
		runner.stdin.end();

		await waitFor("the command to end", () =>
			isRunning(command) ? null : true,
		);
	});

	it("ends with the status its command ended with", async () => {
		process.kill(command, "SIGKILL");
		const [status] = await once(runner, "exit");

		expect(status).toBe(128 + 9);
	});
});
