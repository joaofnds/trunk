import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { safeInvoke } from "../invoke.js";
import { plural } from "../plural.js";

interface Destination {
	readonly shown: string;
	/** The commit HEAD moves to, or null for a branch, which keeps its own. */
	readonly oid: string | null;
}

const DETACHING =
	"Checkout this commit in detached HEAD mode? You won't be on any branch.";
const SAVING_LATER = "Create a branch afterward to save your work.";

/** Asks only when the checkout may leave commits on no branch or tag. */
export async function agreesToLeave(
	path: string,
	to: Destination,
): Promise<boolean> {
	const left = await commitsLeftBehind(path, to);
	if (left === 0) return true;

	return ask(leftBehindText(left, to), {
		title: "Leave Commits Behind",
		kind: "warning",
		okLabel: "Checkout Anyway",
	});
}

/** Asks every time, since the user ends up on no branch. */
export async function agreesToDetach(
	path: string,
	to: Destination,
): Promise<boolean> {
	const left = await commitsLeftBehind(path, to);
	const message =
		left === 0
			? `${DETACHING} ${SAVING_LATER}`
			: [leftBehindText(left, to), "", DETACHING];

	return ask(message, {
		title: "Checkout Commit",
		kind: "warning",
		okLabel: left === 0 ? "Checkout" : "Checkout Anyway",
	});
}

function commitsLeftBehind(
	path: string,
	{ oid }: Destination,
): Promise<number | null> {
	return safeInvoke("commits_left_behind", { path, to: oid }).catch(() => null);
}

function leftBehindText(left: number | null, { shown }: Destination): string {
	const checkingOut = `checking out '${forDisplay(shown)}'`;
	if (left === null) {
		return `Trunk could not check whether ${checkingOut} leaves commits behind that no branch or tag contains.`;
	}

	const [are, them] = left === 1 ? ["is", "it"] : ["are", "them"];

	return `${plural(left, "commit")} here ${are} on no branch or tag, and ${checkingOut} leaves ${them} behind. To keep ${them}, create a branch here first.`;
}
