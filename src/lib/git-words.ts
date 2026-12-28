import type { ErrorCode } from "./command-replies.js";
import { TrunkError } from "./trunk-error.js";

const PASSED_ON: ReadonlySet<TrunkError["code"]> = new Set<ErrorCode>([
	"blame_error",
	"blame_ignore_list",
	"checkout_error",
	"cherry_pick_error",
	"commit_error",
	"file_history_error",
	"merge_error",
	"not_fast_forward",
	"rebase_error",
	"remote_error",
	"reset_error",
	"revert_error",
	"stage_failed",
	"undo_error",
]);

/** Whether the message is what git, a hook it ran or libgit2 printed, which never
 *  says what the user asked for. */
export function isInGitsWords(error: unknown): boolean {
	return (
		error instanceof TrunkError &&
		(PASSED_ON.has(error.code) || error.code.startsWith("git_"))
	);
}

const COMPLAINT = /^(fatal|error): /;
const HINT = /^hint:/;
const PUSHED_NOTHING = /^error: failed to push some refs to /;

/** The hints name commands to type, and git's last line about a push only says it
 *  failed, so what is left is the reason. */
export function reasonInGitsWords(printed: string): string {
	const lines = printed.split("\n").filter((line) => !HINT.test(line));
	const reasons = lines.filter((line) => !PUSHED_NOTHING.test(line));
	const told = reasons.some((line) => line.trim() !== "") ? reasons : lines;

	return told
		.map((line) => line.replace(COMPLAINT, ""))
		.join("\n")
		.trim();
}
