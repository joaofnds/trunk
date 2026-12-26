import type { CopyAfterPull } from "../command-replies.js";

/** `message` with what became of the copy taken before a pull said after it. */
export function withSafetyCopy(
	message: string,
	copy: CopyAfterPull | null,
): string {
	if (copy === null) return message;

	const ended = message.trimEnd();
	const sentence = /[.!?]$/.test(ended) ? ended : `${ended}.`;
	return `${sentence} ${describeSafetyCopy(copy)}`;
}

function describeSafetyCopy(copy: CopyAfterPull): string {
	switch (copy.kind) {
		case "kept":
			return `Trunk also kept a copy of your changes from before the pull in the stash, named “${copy.name}”.`;
		case "not_saved":
			return `Trunk could not save a copy of your changes before the pull: ${withoutLooseEnd(copy.why)}`;
	}
}

/** libgit2 ends some messages with a colon and no cause after it. */
function withoutLooseEnd(message: string): string {
	return message.replace(/[:\s]+$/, "");
}
