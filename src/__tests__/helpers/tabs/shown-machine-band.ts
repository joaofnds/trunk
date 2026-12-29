import { render, screen } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { onTestFinished } from "vitest";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import MachineBand from "../../../components/tabs/MachineBand.svelte";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../../lib/machines/machine-connections.svelte.js";
import {
	COMMIT,
	reportWriteFailure,
} from "../../../lib/machines/unconfirmed-writes.svelte.js";
import { TrunkError } from "../../../lib/trunk-error.js";

const ON_DELTA = "tailnet://delta/home/me/atlas";

export function showBand(repoPath = ON_DELTA) {
	const scheduler = new FakeScheduler();
	const tries: string[] = [];
	const connections = new MachineConnections(scheduler, (machine) => {
		tries.push(machine);
		return new Promise(() => {});
	});
	render(MachineBand, {
		props: { repoPath },
		context: new Map<symbol, unknown>([[MACHINE_CONNECTIONS, connections]]),
	});

	return { scheduler, tries, connections };
}

export function endCommit(
	connections: MachineConnections,
	onRepository = ON_DELTA,
): void {
	reportWriteFailure(connections.unconfirmed, {
		repoPath: onRepository,
		write: COMMIT,
		rejection: new TrunkError({
			code: "connection_ended",
			message: "The connection to delta ended before it answered.",
		}),
		fallback: "Could not commit",
	});
	flushSync();
}

export function controlAfterTheBand(name: string): HTMLButtonElement {
	const control = document.createElement("button");
	control.textContent = name;
	document.body.append(control);
	onTestFinished(() => control.remove());

	return control;
}

export function bandRegion(): HTMLElement | null {
	return screen.queryByRole("region", { name: "Connection to delta" });
}

export function bandDot(): Element | null | undefined {
	return bandRegion()?.querySelector('[aria-hidden="true"]');
}

export function bandLines(): string[] {
	return Array.from(bandRegion()?.querySelectorAll("p") ?? []).map(
		(line) => line.textContent ?? "",
	);
}
