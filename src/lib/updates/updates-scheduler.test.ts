import { setImmediate } from "node:timers/promises";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { UpdateChecks } from "../../__tests__/helpers/updates/update-checks.js";
import { updates } from "./updates.js";
import { UpdateCheckScheduler } from "./updates-scheduler.js";

afterEach(() => clearMocks());

describe(UpdateCheckScheduler, () => {
	it("retries a structured native check failure through the real IPC adapter", async () => {
		const commands: string[] = [];
		mockIPC((command) => {
			commands.push(command);
			return Promise.reject(
				JSON.stringify({ code: "update_error", message: "offline" }),
			);
		});
		const checks = new UpdateChecks({
			check: async () => {
				await updates.check();
			},
		});
		checks.start();

		await checks.advance(15_000);
		await setImmediate();
		await checks.advance(60_000);
		await setImmediate();

		expect(commands).toEqual(["updates_check", "updates_check"]);
	});

	it.each([
		{ random: 0, delay: 48_000 },
		{ random: 1, delay: 72_000 },
	])("jitters a retry to $delay milliseconds", async ({ random, delay }) => {
		const checks = new UpdateChecks({ random });
		checks.start();
		await checks.advance(15_000);

		await checks.advance(delay - 1);
		expect(checks.startedAt).toHaveLength(1);
		await checks.advance(1);

		expect(checks.startedAt).toHaveLength(2);
	});

	it("bounds retries while keeping the regular check schedule", async () => {
		const checks = new UpdateChecks();
		checks.start();

		await checks.advance(15_000);
		await checks.advance(60_000);
		await checks.advance(120_000);
		await checks.advance(240_000);
		await checks.advance(60 * 60_000);

		expect(checks.startedAt).toEqual([15_000, 75_000, 195_000, 435_000]);
		await checks.advance(3 * 60 * 60_000);
		expect(checks.startedAt).toHaveLength(5);
	});

	it("preserves the remaining retry delay across preparation", async () => {
		const checks = new UpdateChecks();
		checks.start();
		await checks.advance(15_000);
		await checks.advance(20_000);

		checks.pause();
		await checks.advance(500_000);
		expect(checks.clock.pending).toBe(0);
		checks.start();
		await checks.advance(39_999);
		expect(checks.startedAt).toHaveLength(1);
		await checks.advance(1);

		expect(checks.startedAt).toHaveLength(2);
	});

	it("resets the exhausted budget after an explicit action", async () => {
		const checks = new UpdateChecks();
		checks.start();
		await checks.advance(15_000);
		await checks.advance(60_000);
		await checks.advance(120_000);
		await checks.advance(240_000);

		checks.reset();
		await checks.advance(4 * 60 * 60_000);
		await checks.advance(60_000);

		expect(checks.startedAt).toHaveLength(6);
	});

	it("clears retry attempts after a successful check and stops when disabled", async () => {
		const checks = new UpdateChecks();
		checks.start();
		await checks.advance(15_000);
		checks.succeed();
		await checks.advance(60_000);
		await checks.advance(240_000);
		expect(checks.startedAt).toHaveLength(2);

		checks.stop();
		await checks.advance(4 * 60 * 60_000);

		expect(checks.startedAt).toHaveLength(2);
		expect(checks.clock.pending).toBe(0);
	});
});
