import type { SentCommand } from "../../../tests/app/harness/internals.js";
import type { TrunkError } from "../../lib/invoke.js";

type Args = Record<string, unknown>;

export interface HeldReply {
	entered: Promise<Args>;
	release(value: unknown): void;
	reject(error: TrunkError | string): void;
}

interface NextReply {
	matches(args: Args): boolean;
	reply(args: Args): Promise<unknown>;
}

/** The calls to come that a test answers one at a time, each command's in the
 *  order the test asked for them. */
export class NextReplies {
	private readonly queued = new Map<SentCommand, NextReply[]>();

	/** Leaves the next matching call of `command` running until the test settles
	 *  it. */
	hold(command: SentCommand, matches: NextReply["matches"]): HeldReply {
		const entered = Promise.withResolvers<Args>();
		const answer = Promise.withResolvers<unknown>();
		this.queue(command, {
			matches,
			reply: (args) => {
				entered.resolve(args);

				return answer.promise;
			},
		});

		return {
			entered: entered.promise,
			release: answer.resolve,
			reject: answer.reject,
		};
	}

	/** Has the next matching call of `command` fail with `error`. */
	refuse(
		command: SentCommand,
		error: TrunkError,
		matches: NextReply["matches"],
	): void {
		this.queue(command, {
			matches,
			reply: () => Promise.reject(error),
		});
	}

	/** The reply this call of `command` was asked for, or undefined for a call
	 *  nothing was asked of. */
	take(command: SentCommand, args: Args): Promise<unknown> | undefined {
		const queued = this.queued.get(command) ?? [];
		const index = queued.findIndex((next) => next.matches(args));
		if (index === -1) return undefined;

		return queued.splice(index, 1)[0].reply(args);
	}

	clear(): void {
		this.queued.clear();
	}

	private queue(command: SentCommand, next: NextReply): void {
		this.queued.set(command, [...(this.queued.get(command) ?? []), next]);
	}
}
