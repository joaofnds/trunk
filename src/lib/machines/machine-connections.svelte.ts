import { getContext, onDestroy, setContext } from "svelte";
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { onAppEvent } from "../app-event.js";
import type { MachineLink } from "../event-payloads.js";
import { safeInvoke } from "../invoke.js";
import { getScheduler, type Scheduler } from "../scheduler.js";
import { clearErrorsSaying } from "../toast.svelte.js";
import { ReconnectWait } from "./reconnect-wait.js";
import { UnconfirmedWrites } from "./unconfirmed-writes.svelte.js";

export interface NotConnected {
	readonly reason: string | null;
	readonly needsAChange: boolean;
	/** The tries made by themselves go unsaid, since one is made every few
	 *  seconds at most and saying each would have what shows the machine
	 *  flicker. */
	readonly trying: boolean;
}

type Lost = Omit<NotConnected, "trying">;

function notConnectedTo(machine: string): string {
	return `Not connected to ${machine}.`;
}

export interface ConnectionStanding {
	readonly tone: "attention" | "fault" | "busy";
	readonly says: string;
	readonly next: string;
}

function toneOf(lost: NotConnected): ConnectionStanding["tone"] {
	if (lost.trying) return "busy";

	return lost.needsAChange ? "fault" : "attention";
}

function standing(machine: string, lost: NotConnected): ConnectionStanding {
	return {
		tone: toneOf(lost),
		says: lost.trying ? `Connecting to ${machine}…` : notConnectedTo(machine),
		next: lost.needsAChange
			? `Trunk keeps trying, but this needs a change on ${machine} or in Tailscale first.`
			: "Trunk tries again by itself.",
	};
}

export class MachineConnections {
	readonly unconfirmed = new UnconfirmedWrites();
	readonly #lost = new SvelteMap<string, Lost>();
	readonly #waits = new Map<string, ReconnectWait>();
	readonly #beingTried = new Set<string>();
	readonly #asked = new SvelteSet<string>();
	readonly #scheduler: Scheduler;
	readonly #reconnect: (machine: string) => Promise<void>;

	constructor(
		scheduler: Scheduler,
		reconnect: (machine: string) => Promise<void>,
	) {
		this.#scheduler = scheduler;
		this.#reconnect = reconnect;
	}

	notConnected(machine: string): NotConnected | null {
		const lost = this.#lost.get(machine);
		if (!lost) return null;

		return { ...lost, trying: this.#asked.has(machine) };
	}

	standingOf(machine: string): ConnectionStanding | null {
		const lost = this.notConnected(machine);

		return lost && standing(machine, lost);
	}

	heard(link: MachineLink): void {
		if (link.connected) {
			this.#connected(link.machine);
			return;
		}

		this.#lost.set(link.machine, {
			reason: link.reason,
			needsAChange: link.needs_a_change,
		});
		this.#waitFor(link.machine).start();
	}

	/** A command was refused for no connection, which the backend may not have
	 *  told yet, or may have told before this. The next try says how it stands. */
	refused(machine: string): void {
		if (this.#lost.has(machine)) return;

		this.heard({
			machine,
			connected: false,
			reason: null,
			needs_a_change: false,
		});
	}

	retry(machine: string): void {
		if (!this.#lost.has(machine)) return;

		this.#asked.add(machine);
		if (this.#beingTried.has(machine)) return;

		this.#waitFor(machine).cancel();
		this.#try(machine);
	}

	dispose(): void {
		for (const wait of this.#waits.values()) wait.cancel();

		this.#waits.clear();
		this.#lost.clear();
		this.unconfirmed.clear();
	}

	#connected(machine: string): void {
		this.#lost.delete(machine);
		this.#waits.get(machine)?.connected();
	}

	#waitFor(machine: string): ReconnectWait {
		const known = this.#waits.get(machine);
		if (known) return known;

		const wait = new ReconnectWait(this.#scheduler, () => this.#try(machine));
		this.#waits.set(machine, wait);

		return wait;
	}

	#try(machine: string): void {
		this.#beingTried.add(machine);
		this.#reconnect(machine)
			.catch(() => {
				if (this.#lost.has(machine)) this.#waitFor(machine).start();
			})
			.finally(() => {
				this.#beingTried.delete(machine);
				this.#asked.delete(machine);
			});
	}
}

export const MACHINE_CONNECTIONS = Symbol("machine-connections");

export function provideMachineConnections(): void {
	const connections = new MachineConnections(getScheduler(), (machine) =>
		safeInvoke("reconnect_machine", { machine }),
	);
	setContext(MACHINE_CONNECTIONS, connections);

	onAppEvent("machine-connection-changed", (link) => {
		connections.heard(link);
		if (link.connected) clearErrorsSaying(notConnectedTo(link.machine));
	});
	onDestroy(() => connections.dispose());
}

export function machineConnections(): MachineConnections | undefined {
	return getContext<MachineConnections | undefined>(MACHINE_CONNECTIONS);
}
