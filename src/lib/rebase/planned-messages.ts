import type { RebaseAction } from "../command-arguments.js";
import { joinMessage } from "../message-parts.js";

interface ReplayedCommit {
	readonly oid: string;
	readonly summary: string;
	readonly body: string;
	readonly action: RebaseAction;
}

export interface PlannedMessage {
	readonly covers: string;
	readonly shown: string;
	readonly text: string;
	readonly written: boolean;
}

/** Whether git needs to be handed a message to end up with it. One it prepares
 *  itself loses the lines that look like its own comments. */
export function gitNeeds({ text, written }: PlannedMessage): boolean {
	return written || /^#/m.test(text);
}

export type WrittenMessages = ReadonlyMap<string, string>;

/** The message each commit ends up with, the oldest first, as git replays
 *  them. */
export function plannedMessages(
	commits: readonly ReplayedCommit[],
	written: WrittenMessages,
): PlannedMessage[] {
	const messages: PlannedMessage[] = [];
	let kept: PlannedMessage | null = null;
	for (const commit of commits) {
		const own = ownMessage(commit, written);
		const message: PlannedMessage =
			commit.action === "squash" && kept !== null
				? squashMessage({ into: kept, own, written })
				: own;
		messages.push(message);
		if (commit.action !== "drop") kept = message;
	}

	return messages;
}

function ownMessage(
	commit: ReplayedCommit,
	written: WrittenMessages,
): PlannedMessage {
	const keepsGits = commit.action === "pick" || commit.action === "drop";
	const rewritten = keepsGits ? undefined : written.get(commit.oid);

	return {
		covers: commit.oid,
		shown: rewritten ?? commit.summary,
		text: rewritten ?? joinMessage(commit),
		written: rewritten !== undefined,
	};
}

function squashMessage({
	into,
	own,
	written,
}: {
	readonly into: PlannedMessage;
	readonly own: PlannedMessage;
	readonly written: WrittenMessages;
}): PlannedMessage {
	const covers = `${into.covers} ${own.covers}`;
	const combined = written.get(covers);

	return {
		covers,
		shown: combined ?? own.shown,
		text: combined ?? `${into.text}\n\n${own.text}`,
		written: combined !== undefined || into.written || own.written,
	};
}
