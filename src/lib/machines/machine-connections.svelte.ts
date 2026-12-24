import { getContext, onDestroy, setContext } from "svelte";
import { SvelteMap, SvelteSet } from "svelte/reactivity";
import { onAppEvent } from "../app-event.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke, type TrunkError } from "../invoke.js";
import { getScheduler, type Scheduler } from "../scheduler.js";
import { clearErrorsSaying } from "../toast.svelte.js";

/** What the app says of a machine in `machine-connection-changed`. */
export interface MachineLink {
	readonly machine: string;
	/** False while the window has repositories open there that no connection
	 *  reaches. */
	readonly connected: boolean;
	/** Why the last try at connecting failed. Null when none was made. */
	readonly reason: string | null;
	/** The last try failed for something a later try alone does not mend,
	 *  such as Tailscale off on this machine or Trunk not serving on that one. */
	readonly needs_a_change: boolean;
}

/** A machine the window has repositories open on and cannot reach. */
export interface NotConnected {
	/** Why the last try at connecting failed. Null when none was made. */
	readonly reason: string | null;
	/** The last try failed for something only a change on either machine, or
	 *  in Tailscale, mends. The tries go on all the same. */
	readonly needsAChange: boolean;
	/** A try the user asked for is under way. The tries made by themselves go
	 *  unsaid, since one is made every few seconds at most and saying each would
	 *  have what shows the machine flicker. */
	readonly trying: boolean;
}

/** What the app last said of a machine it cannot reach. */
type Lost = Omit<NotConnected, "trying">;

/** What the tab of a repository on `machine` says while it cannot be reached,
 *  which is also what the app answers a command for a repository there. */
function notConnectedTo(machine: string): string {
	return `Not connected to ${machine}.`;
}

/** How a machine the window cannot reach stands, in the words and the tone
 *  of the band over its repository and of its tab. */
export interface Standing {
	readonly tone: "attention" | "fault" | "busy";
	/** The sentence: not connected, or connecting while a try asked for runs. */
	readonly says: string;
	/** What Trunk does next, and whether it needs the user first. */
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

/** A change sent to a repository on another machine, as the band over the
 *  repository names it when the connection that carried it ends before it is
 *  answered. */
export interface Write {
	/** What was sent, as in "before your commit was confirmed". */
	readonly name: string;
	/** Where the user sees whether it was made, as in "The history shows
	 *  which". */
	readonly shownIn: string;
	/** Made twice, it leaves the repository as made once does. A commit made
	 *  twice is two commits, so its note outranks a repeatable one's. */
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

/** What the band over a repository says of a write whose connection ended
 *  before it was answered: the machine may have made it, and Trunk will not send
 *  it again, since a commit sent twice is two commits. */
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

/** A write to the repository at `repoPath` that was rejected, and what to say of
 *  it where the rejection carries no message of its own. */
export interface FailedWrite {
	readonly repoPath: string;
	readonly write: Write;
	readonly rejection: unknown;
	readonly fallback: string;
}

/**
 * Reports a write that failed. One whose connection ended before it was
 * answered is held over the repository as unconfirmed, since the machine may
 * have made it and a toast saying it failed would be wrong; any other failure
 * is a toast.
 */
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

/** Whether a command was rejected because no connection reaches its machine, or
 *  the one it was sent on ended first. The tab of its repository says so by
 *  itself, so a refresh no one asked for says nothing of such a rejection. */
export function failedForNoConnection(rejection: unknown): boolean {
	return isTrunkError(rejection) && NO_CONNECTION.has(rejection.code);
}

const FIRST_WAIT_MS = 1000;
export const LONGEST_WAIT_MS = 5000;
const STAYED_CONNECTED_MS = 30_000;

/** The tries at reaching one machine again. */
interface Tries {
	/** How long the next wait is. */
	waitMs: number;
	/** The try being waited for, when one is. */
	timer: number | null;
	/** When the machine was last heard to be connected, while it still is. */
	connectedAtMs: number | null;
}

/**
 * The machines the window cannot reach, and the tries at reaching each again.
 * A try is made a second after the machine is lost, and after each try that
 * leaves it lost the wait doubles, up to five seconds. They go on until the
 * app says the machine is connected, which it also says once the window has
 * nothing open there. The wait starts at a second again only once a machine
 * has stayed connected for thirty seconds, so one whose server ends as soon as
 * it is reached is not tried every second for as long as the window is open.
 */
export class MachineConnections {
	readonly #lost = new SvelteMap<string, Lost>();
	readonly #tries = new Map<string, Tries>();
	readonly #beingTried = new Set<string>();
	readonly #asked = new SvelteSet<string>();
	/** The write each repository sent whose connection ended before it was
	 *  answered, until the user dismisses it. */
	readonly #unconfirmed = new SvelteMap<string, Write>();
	readonly #scheduler: Scheduler;
	readonly #reconnect: (machine: string) => Promise<void>;

	/** `reconnect` asks the app for one try at `machine`. How the try went is
	 *  heard through `heard`, and it rejects only when no try could be made. */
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

	/** How `machine` stands while the window cannot reach it, as the band and
	 *  the tab say it. */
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

	/** Try `machine` now, in place of the try being waited for. A try already
	 *  being made is the one this asks for. */
	retry(machine: string): void {
		const tries = this.#tries.get(machine);
		if (!tries || !this.#lost.has(machine)) return;

		this.#asked.add(machine);
		if (this.#beingTried.has(machine)) return;

		this.#cancel(tries);
		this.#try(machine);
	}

	/** The write to the repository at `repoPath` whose connection ended before
	 *  it was answered, which the user has not dismissed. */
	unconfirmedWrite(repoPath: string): Write | null {
		return this.#unconfirmed.get(repoPath) ?? null;
	}

	/** Holds `write` over the repository at `repoPath` until it is dismissed,
	 *  in place of a note held there already unless that one is a write that
	 *  is not repeatable and this one is. */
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

/**
 * Gives the components under the one that calls this the window's connections
 * to other machines, kept to what the app says of them for as long as that
 * component lives.
 */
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

/** The window's connections to other machines, where a component above
 *  provides them. */
export function machineConnections(): MachineConnections | undefined {
	return getContext<MachineConnections | undefined>(MACHINE_CONNECTIONS);
}
