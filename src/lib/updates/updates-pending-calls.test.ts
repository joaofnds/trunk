import { setImmediate } from "node:timers";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, describe, expect, it } from "vitest";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import { anUpdatePermit } from "../../__tests__/helpers/update-permit.js";
import { ask } from "../dialog.js";
import { invokeForUpdate, invokesSettled, safeInvoke } from "../invoke.js";
import { realScheduler } from "../scheduler.js";
import { setUpdateFrozen } from "../update-freeze.js";
import { UpdatePreparation } from "./updates-lifecycle.js";

function barrier() {
	let release = () => {};
	const promise = new Promise<void>((resolve) => {
		release = resolve;
	});
	return { promise, release };
}

/** Fires the restart's zero-delay looks at pending work, one per turn. */
async function look(clock: FakeScheduler, times: number): Promise<void> {
	for (let turn = 0; turn < times; turn += 1) {
		clock.advanceBy(0);
		await new Promise<void>((resolve) => setImmediate(resolve));
	}
}

afterEach(() => {
	setUpdateFrozen(false);
	clearMocks();
});

describe("a restart to update", () => {
	it("waits for a pending Git operation, which stays cancellable, before installing", async () => {
		const operation = barrier();
		mockIPC((command) =>
			command === "git_push" ? operation.promise : undefined,
		);
		const pending = safeInvoke("git_push", { path: "/repo" });
		let installed = false;
		const preparation = new UpdatePreparation({
			prepare: async () => anUpdatePermit("permit"),
			drained: async () => {},
			install: async () => {
				installed = true;
			},
			abort: async () => {},
			freeze: setUpdateFrozen,
			settle: () => invokesSettled(realScheduler),
			waiting: () => {},
		});

		const restart = preparation.install("2.0.0");
		await safeInvoke("cancel_remote_op", { path: "/repo" });

		expect(installed).toBe(false);
		operation.release();
		await pending;
		await restart;
		expect(installed).toBe(true);
	});

	it("waits for the answer to a confirm dialog and the call it leads to", async () => {
		const answer = barrier();
		const calls: string[] = [];
		mockIPC((command) => {
			calls.push(command);
			return command === "plugin:dialog|message"
				? answer.promise.then(() => "Discard All")
				: null;
		});
		const clock = new FakeScheduler();
		const preparation = new UpdatePreparation({
			prepare: async () => anUpdatePermit("permit"),
			drained: async () => {},
			install: async () => {
				calls.push("install");
			},
			abort: async () => {},
			freeze: setUpdateFrozen,
			settle: () => invokesSettled(clock),
			waiting: () => {},
		});
		const discarded = ask("Discard all changes?", {
			title: "Discard All Changes",
			kind: "warning",
			okLabel: "Discard All",
		}).then(() => safeInvoke("discard_all", { path: "/repo", filePaths: [] }));

		const restart = preparation.install("2.0.0");
		await look(clock, 2);
		answer.release();
		await discarded;
		await look(clock, 4);
		await restart;

		expect(calls).toEqual(["plugin:dialog|message", "discard_all", "install"]);
	});

	it("holds back a command that is no save it waits for", async () => {
		setUpdateFrozen(true);

		await expect(
			safeInvoke("prefs_set", { key: "ordinary", value: 1 }),
		).rejects.toMatchObject({ code: "update_preparing" });
	});

	it("lets a save through under its permit", async () => {
		const sent: unknown[] = [];
		mockIPC((command, args) => {
			sent.push([command, args]);
		});
		setUpdateFrozen(true);

		await invokeForUpdate(anUpdatePermit("permit"), "prefs_set", {
			key: "zoom",
			value: 1,
		});

		expect(sent).toEqual([
			["prefs_set", { key: "zoom", value: 1, __updatePermit: "permit" }],
		]);
	});
});
