import type { InvokeRecord, SentCommand } from "./internals.js";

type CommandArguments = Readonly<Record<string, unknown>>;

/** One command call a test holds. */
export interface HeldCall {
	/** Resolves once the call waits. */
	readonly entered: Promise<void>;
	release(): void;
}

/** The command calls a test holds, each kept waiting on the test itself rather
 *  than on a delay. A hold given arguments covers only the calls that carry
 *  them. */
export class HeldCommands {
	readonly #every = new Set<Hold>();
	readonly #next = new Set<Hold>();
	readonly #nextReply = new Set<Hold>();
	readonly #keptFromHost: Hold[] = [];

	/** How many calls wait here instead of reaching the host. */
	get keptFromHost(): number {
		return this.#keptFromHost.reduce((sum, { waiting }) => sum + waiting, 0);
	}

	/** Keeps every covered call of `command` from the host. The returned release
	 *  lets them all go, and those that follow. */
	every(command: SentCommand, args: CommandArguments = {}): () => void {
		const hold = new Hold(command, args);
		this.#every.add(hold);
		this.#keptFromHost.push(hold);

		return () => {
			this.#every.delete(hold);
			hold.release();
		};
	}

	/** Keeps the next covered call of `command` from the host. */
	next(command: SentCommand, args: CommandArguments = {}): HeldCall {
		const hold = new Hold(command, args);
		this.#next.add(hold);
		this.#keptFromHost.push(hold);

		return hold;
	}

	/** Lets the next call of `command` reach the host and keeps its answer from
	 *  the application. */
	nextReply(command: SentCommand): HeldCall {
		const hold = new Hold(command, {});
		this.#nextReply.add(hold);

		return hold;
	}

	/** The hold that keeps `call` from the host. */
	ofCall(call: InvokeRecord): Hold | undefined {
		return taken(this.#next, call) ?? first(this.#every, call);
	}

	/** The hold that will keep the answer to `call` from the application. */
	ofReply(call: InvokeRecord): Hold | undefined {
		return taken(this.#nextReply, call);
	}
}

class Hold implements HeldCall {
	readonly #entered = Promise.withResolvers<void>();
	readonly #released = Promise.withResolvers<void>();
	#waiting = 0;

	constructor(
		private readonly command: SentCommand,
		private readonly args: CommandArguments,
	) {}

	get entered(): Promise<void> {
		return this.#entered.promise;
	}

	get waiting(): number {
		return this.#waiting;
	}

	covers({ cmd, args }: InvokeRecord): boolean {
		return (
			cmd === this.command &&
			Object.entries(this.args).every(([name, value]) => args[name] === value)
		);
	}

	wait(): Promise<void> {
		this.#waiting += 1;
		this.#entered.resolve();

		return this.#released.promise;
	}

	/** The count falls here, not once the calls resume, because a released call
	 *  still counted as waiting for a microtask reads as an application at rest. */
	release(): void {
		this.#waiting = 0;
		this.#released.resolve();
	}
}

function first(holds: ReadonlySet<Hold>, call: InvokeRecord): Hold | undefined {
	return [...holds].find((hold) => hold.covers(call));
}

function taken(holds: Set<Hold>, call: InvokeRecord): Hold | undefined {
	const hold = first(holds, call);
	if (hold) holds.delete(hold);

	return hold;
}
