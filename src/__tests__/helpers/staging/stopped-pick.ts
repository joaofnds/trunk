import type { Conclusion } from "../../../lib/command-replies.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

interface StoppedPick {
	readonly continue: "cherry_pick_continue" | "revert_continue";
	readonly message: string;
}

export function askForAMessage(
	host: RepositoryReadHost,
	pick: StoppedPick,
	concluded: Conclusion = { kind: "committed" },
): void {
	host.seedResponse("get_merge_message", pick.message);
	host.answers(
		pick.continue,
		({ message }): Conclusion =>
			message == null ? { kind: "needs_message" } : concluded,
	);
}

export function messagesContinuedWith(
	host: RepositoryReadHost,
	pick: StoppedPick,
) {
	return host.sent(pick.continue).map(({ message }) => message);
}
