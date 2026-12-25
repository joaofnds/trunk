import type {
	Replies,
	SentArguments,
	SentCommand,
} from "../../../tests/app/harness/sent-command.js";
import type { TrunkError } from "../../lib/invoke.js";

type Args = Record<string, unknown>;

export interface HeldReply<Command extends SentCommand> {
	readonly entered: Promise<SentArguments[Command]>;
	release(value: Replies[Command]): void;
	reject(error: TrunkError | string): void;
}

export type Matches<Command extends SentCommand> = (
	args: SentArguments[Command],
) => boolean;

const TEST_ENDED: TrunkError = {
	code: "unknown_error",
	message: "The test ended.",
};

interface NextReply {
	matches(args: Args): boolean;
	reply(args: Args): Promise<unknown>;
}

export class NextReplies {
	private readonly queued = new Map<SentCommand, NextReply[]>();
	private readonly held = new Set<PromiseWithResolvers<unknown>>();

	hold<Command extends SentCommand>(
		command: Command,
		matches: Matches<Command>,
	): HeldReply<Command> {
		const entered = Promise.withResolvers<SentArguments[Command]>();
		const answer = Promise.withResolvers<unknown>();
		this.queue(command, {
			matches: (args) => matches(args as SentArguments[Command]),
			reply: (args) => {
				entered.resolve(args as SentArguments[Command]);
				this.held.add(answer);

				return answer.promise;
			},
		});

		return {
			entered: entered.promise,
			release: answer.resolve,
			reject: answer.reject,
		};
	}

	refuse<Command extends SentCommand>(
		command: Command,
		error: TrunkError,
		matches: Matches<Command>,
	): void {
		this.queue(command, {
			matches: (args) => matches(args as SentArguments[Command]),
			reply: () => Promise.reject(error),
		});
	}

	take(command: SentCommand, args: Args): Promise<unknown> | undefined {
		const queued = this.queued.get(command) ?? [];
		const index = queued.findIndex((next) => next.matches(args));
		if (index === -1) return undefined;

		return queued.splice(index, 1)[0].reply(args);
	}

	clear(): void {
		this.queued.clear();
	}

	/** Fails every call still held. The window counts the calls it waits for
	 *  across tests, so one left running would hold up a later test's restart. */
	abandon(): void {
		for (const answer of this.held) answer.reject(TEST_ENDED);
		this.held.clear();
	}

	private queue(command: SentCommand, next: NextReply): void {
		this.queued.set(command, [...(this.queued.get(command) ?? []), next]);
	}
}
