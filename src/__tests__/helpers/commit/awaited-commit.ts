import { render } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import CommitDetailLoading from "../../../components/commit/CommitDetailLoading.svelte";
import {
	MACHINE_CONNECTIONS,
	MachineConnections,
} from "../../../lib/machines/machine-connections.svelte.js";
import { loseDelta } from "../lost-mac.js";

export const pending = {
	oid: "abc123def4567890",
	onclose: () => {},
	steps: { shown: null, from: null, stepsOnKeys: true, goTo: () => {} },
	awaiting: null,
};

export function awaitingDelta({
	needsAChange,
}: {
	readonly needsAChange: boolean;
}) {
	const connections = new MachineConnections(
		new FakeScheduler(),
		async () => {},
	);
	loseDelta(connections, { needsAChange });
	render(CommitDetailLoading, {
		props: { ...pending, awaiting: "delta" },
		context: new Map<symbol, unknown>([[MACHINE_CONNECTIONS, connections]]),
	});
	flushSync();
}
