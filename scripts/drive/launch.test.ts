import { EventEmitter } from "node:events";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { DriveError } from "./client.js";
import { listeningIn, preferencesOpening } from "./launch.js";

describe("preferencesOpening", () => {
	it.each([
		["/Users/ada/code/atlas", "atlas"],
		["tailnet://delta/Users/ada/code/atlas", "atlas on delta"],
	])("names the tab on %s as the app does, %s", (repo, name) => {
		expect(preferencesOpening(repo).open_tabs[0].repoName).toBe(name);
	});
});

describe("listeningIn", () => {
	class FakeInstance extends EventEmitter {
		killed = false;

		kill(): boolean {
			this.killed = true;
			return true;
		}
	}

	let dir: string;

	beforeEach(() => {
		vi.useFakeTimers();
		dir = mkdtempSync(join(tmpdir(), "trunk-drive-test-"));
	});
	afterEach(() => {
		vi.useRealTimers();
		rmSync(dir, { recursive: true });
	});

	it("resolves once the instance writes its listening file, with no file event", async () => {
		const instance = new FakeInstance();
		let listens = false;
		void listeningIn(dir, instance, 60_000).then(() => {
			listens = true;
		});

		writeFileSync(join(dir, "listening"), "1");
		await vi.advanceTimersByTimeAsync(1_000);

		expect(listens).toBe(true);
		expect(instance.killed).toBe(false);
	});

	it("stops the instance when it never says it listens", async () => {
		const instance = new FakeInstance();
		const listening = listeningIn(dir, instance, 60_000);
		const outcome = expect(listening).rejects.toBeInstanceOf(DriveError);

		await vi.advanceTimersByTimeAsync(60_000);

		await outcome;
		expect(instance.killed).toBe(true);
	});

	it("reports an instance that exits before it listens", async () => {
		const instance = new FakeInstance();
		const listening = listeningIn(dir, instance, 60_000);

		instance.emit("exit", 1);

		await expect(listening).rejects.toThrow("the instance exited with 1");
	});
});
