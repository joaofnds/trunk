import { flushSync } from "svelte";
import type { MachineConnections } from "../../lib/machines/machine-connections.svelte.js";

export const COULD_NOT_BE_REACHED = "it could not be reached";

export function loseDelta(
	connections: MachineConnections,
	{
		reason = COULD_NOT_BE_REACHED,
		needsAChange = false,
	}: { reason?: string | null; needsAChange?: boolean } = {},
): void {
	connections.heard({
		machine: "delta",
		connected: false,
		reason,
		needs_a_change: needsAChange,
	});
	flushSync();
}
