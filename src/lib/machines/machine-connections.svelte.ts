import { getContext, onDestroy, setContext } from "svelte";
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { onAppEvent } from "../app-event.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke, type TrunkError } from "../invoke.js";
import { getScheduler, type Scheduler } from "../scheduler.js";
import { clearErrorsSaying } from "../toast.svelte.js";

export interface MachineLink {
	readonly machine: string;
	readonly connected: boolean;
	readonly reason: string | null;
	readonly needs_a_change: boolean;
}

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

export interface Standing {
	readonly tone: "attention" | "fault" | "busy";
	readonly says: string;
	readonly next: string;
}

function toneOf(lost: NotConnected): Standing["tone"] {
	if (lost.trying) return "busy";

	return lost.needsAChange ? "fault" : "attention";
}

export function standing(machine: string, lost: NotConnected): Standing {
	return {
		tone: toneOf(lost),
		says: lost.trying ? `Connecting to ${machine}…` : notConnectedTo(machine),
		next: lost.needsAChange
			? `Trunk keeps trying, but this needs a change on ${machine} or in Tailscale first.`
			: "Trunk tries again by itself.",
	};
}

export interface Write {
	readonly name: string;
	readonly shownIn: string;
	/** A commit made twice is two commits, so its note outranks a repeatable
	 *  one's. */
	readonly repeatable: boolean;
}

export const COMMIT: Write = {
	name: "your commit",
	shownIn: "The history",
	repeatable: false,
};
export const AMEND: Write = {
	name: "your amend",
	shownIn: "The history",
	repeatable: false,
};
export const STAGING: Write = {
	name: "staging",
	shownIn: "The staging panel",
	repeatable: true,
};
export const UNSTAGING: Write = {
	name: "unstaging",
	shownIn: "The staging panel",
	repeatable: true,
};
export const DISCARD: Write = {
	name: "the discard",
	shownIn: "The staging panel",
	repeatable: true,
};

export interface Unconfirmed {
	readonly says: string;
	readonly next: string;
}

export function unconfirmed(
	machine: string,
	write: Write,
	connected: boolean,
): Unconfirmed {
	const maybe = "It may or may not have been made.";

	return {
		says: `The connection to ${machine} ended before ${write.name} was confirmed.`,
		next: connected
			? `${maybe} ${write.shownIn} shows which; Trunk did not send it again.`
			: `${maybe} ${write.shownIn} shows which once ${machine} answers; Trunk will not send it again by itself.`,
	};
}

export interface FailedWrite {
	readonly repoPath: string;
	readonly write: Write;
	readonly rejection: unknown;
	readonly fallback: string;
}

/** A write whose connection ended before it was answered may have been made,
 *  so a toast saying it failed would be wrong. */
export function reportWriteFailure(
	connections: MachineConnections | undefined,
	{ repoPath, write, rejection, fallback }: FailedWrite,
): void {
	const ended =
		isTrunkError(rejection) && rejection.code === "connection_ended";
	if (connections && ended) {
		connections.holdUnconfirmed(repoPath, write);
		return;
	}

	reportErrorToast(rejection, fallback);
}

const NO_CONNECTION = new Set<TrunkError["code"]>([
	"machine_not_connected",
	"connection_ended",
]);

/** The tab of the repository says so by itself, so a refresh no one asked
 *  for says nothing of such a rejection. */
export function failedForNoConnection(rejection: unknown): boolean {
	return isTrunkError(rejection) && NO_CONNECTION.has(rejection.code);
}

const FIRST_WAIT_MS = 1000;
export const LONGEST_WAIT_MS = 5000;
const STAYED_CONNECTED_MS = 30_000;

interface Tries {
	waitMs: number;
	timer: number | null;
	connectedAtMs: number | null;
}

/** The wait starts at a second again only once a machine has stayed
 *  connected for thirty seconds, so one whose server ends as soon as it is
 *  reached is not tried every second for as long as the window is open. */
export class MachineConnections {
	readonly #lost = new SvelteMap<string, Lost>();
	readonly #tries = new Map<string, Tries>();
	readonly #beingTried = new Set<string>();
	readonly #asked = new SvelteSet<string>();
	readonly #unconfirmed = new SvelteMap<string, Write>();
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

	standingOf(machine: string): Standing | null {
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
		this.#tryLater(link.machine);
	}

	retry(machine: string): void {
		const tries = this.#tries.get(machine);
		if (!tries || !this.#lost.has(machine)) return;

		this.#asked.add(machine);
		if (this.#beingTried.has(machine)) return;

		this.#cancel(tries);
		this.#try(machine);
	}

	unconfirmedWrite(repoPath: string): Write | null {
		return this.#unconfirmed.get(repoPath) ?? null;
	}

	holdUnconfirmed(repoPath: string, write: Write): void {
		const held = this.#unconfirmed.get(repoPath);
		if (held && !held.repeatable && write.repeatable) return;

		this.#unconfirmed.set(repoPath, write);
	}

	dismissUnconfirmed(repoPath: string): void {
		this.#unconfirmed.delete(repoPath);
	}

	dispose(): void {
		for (const tries of this.#tries.values()) this.#cancel(tries);

		this.#tries.clear();
		this.#lost.clear();
		this.#unconfirmed.clear();
	}

	#connected(machine: string): void {
		this.#lost.delete(machine);
		const tries = this.#tries.get(machine);
		if (!tries) return;

		this.#cancel(tries);
		tries.connectedAtMs = this.#scheduler.currentTimeMs();
	}

	#cancel(tries: Tries): void {
		if (tries.timer === null) return;

		this.#scheduler.clearTimeout(tries.timer);
		tries.timer = null;
	}

	#tryLater(machine: string): void {
		const tries = this.#triesSinceItLastStayedConnected(machine);
		if (tries.timer !== null) return;

		tries.timer = this.#scheduler.setTimeout(
			() => {
				tries.timer = null;
				this.#try(machine);
			},
			tries.waitMs,
			{ background: true },
		);
		tries.waitMs = Math.min(tries.waitMs * 2, LONGEST_WAIT_MS);
	}

	#triesSinceItLastStayedConnected(machine: string): Tries {
		const known = this.#tries.get(machine);
		if (known && !this.#stayedConnected(known)) {
			known.connectedAtMs = null;
			return known;
		}

		const tries = { waitMs: FIRST_WAIT_MS, timer: null, connectedAtMs: null };
		this.#tries.set(machine, tries);

		return tries;
	}

	#stayedConnected(tries: Tries): boolean {
		if (tries.connectedAtMs === null) return false;

		const connectedForMs =
			this.#scheduler.currentTimeMs() - tries.connectedAtMs;

		return connectedForMs >= STAYED_CONNECTED_MS;
	}

	#try(machine: string): void {
		this.#beingTried.add(machine);
		this.#reconnect(machine)
			.catch(() => {
				if (this.#lost.has(machine)) this.#tryLater(machine);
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

	onAppEvent<MachineLink>("machine-connection-changed", (link) => {
		connections.heard(link);
		if (link.connected) clearErrorsSaying(notConnectedTo(link.machine));
	});
	onDestroy(() => connections.dispose());
}

export function machineConnections(): MachineConnections | undefined {
	return getContext<MachineConnections | undefined>(MACHINE_CONNECTIONS);
}
