import { setImmediate } from "node:timers/promises";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import { MachineConnections } from "../../../lib/machines/machine-connections.svelte.js";
import { COULD_NOT_BE_REACHED } from "../lost-mac.js";

export function connectionsTrying(
	tries: "fail" | "cannot be made" | "never end" = "fail",
) {
	const clock = new FakeScheduler();
	const triedAt: number[] = [];
	const connections = new MachineConnections(clock, async (machine) => {
		triedAt.push(clock.time);
		if (tries === "cannot be made") throw new Error("preparing an update");

		if (tries === "never end") await new Promise(() => {});
		connections.heard({
			machine,
			connected: false,
			reason: COULD_NOT_BE_REACHED,
			needs_a_change: false,
		});
	});
	async function advance(ms: number) {
		clock.advanceBy(ms);
		await setImmediate();
	}

	async function waitOut(seconds: readonly number[]) {
		for (const wait of seconds) await advance(wait * 1000);
	}

	return { clock, connections, triedAt, advance, waitOut };
}
