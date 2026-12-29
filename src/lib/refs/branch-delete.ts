import type { WorktreeRemoval } from "../command-arguments.js";
import type {
	BranchHold,
	BranchName,
	DeletedBranch,
	RemovalRisk,
} from "../command-replies.js";
import { ask } from "../dialog.js";
import {
	forDisplay,
	MAX_MESSAGE_CHARS,
	MAX_PATH_CHARS,
} from "../display-text.js";
import { safeInvoke } from "../invoke.js";
import { plural } from "../plural.js";
import { shortOid } from "../short-oid.js";
import { TrunkError } from "../trunk-error.js";
import { recordDeletion } from "./undo-redo.svelte.js";

type DeletePrompt =
	| { readonly kind: "ask"; readonly message: string }
	| {
			readonly kind: "remove";
			readonly message: readonly string[];
			readonly okLabel: string;
			readonly removal: WorktreeRemoval;
	  }
	| { readonly kind: "refuse"; readonly message: string };

type DeleteOutcome =
	| { readonly kind: "declined" }
	| { readonly kind: "deleted"; readonly report: string };

const TITLE = "Delete Branch";

const ASK_AGAIN = new Set<TrunkError["code"]>([
	"worktree_at_risk",
	"worktree_changed",
]);

export async function deleteBranch(
	repoPath: string,
	branchName: BranchName,
): Promise<DeleteOutcome> {
	try {
		return await askThenDelete(repoPath, branchName);
	} catch (error) {
		if (!(error instanceof TrunkError) || !ASK_AGAIN.has(error.code)) {
			throw error;
		}

		return await askThenDelete(repoPath, branchName);
	}
}

async function askThenDelete(
	repoPath: string,
	branchName: BranchName,
): Promise<DeleteOutcome> {
	const [hold, lost] = await Promise.all([
		safeInvoke("branch_hold", { path: repoPath, branchName }),
		safeInvoke("commits_only_on_branch", {
			path: repoPath,
			branchName,
		}).catch(() => null),
	]);
	const prompt = deletePrompt(branchName, hold, lost);

	if (prompt.kind === "refuse") {
		throw new TrunkError({ code: "delete_refused", message: prompt.message });
	}

	const confirmed = await ask(prompt.message, {
		title: TITLE,
		kind: "warning",
		okLabel: prompt.kind === "remove" ? prompt.okLabel : "Delete",
	});
	if (!confirmed) return { kind: "declined" };

	let deleted: DeletedBranch;
	try {
		deleted = await safeInvoke("delete_branch", {
			path: repoPath,
			branchName,
			worktree: prompt.kind === "remove" ? prompt.removal : null,
		});
	} catch (error) {
		// The message names worktree paths and the files left behind, which the
		// repository chose, so it is flattened like the question was.
		if (!(error instanceof TrunkError)) throw error;

		throw new TrunkError(
			{
				code: error.code,
				message: forDisplay(refusedText(error, prompt), MAX_MESSAGE_CHARS),
			},
			{ cause: error },
		);
	}

	// A removed worktree cannot come back, which the question already said, so
	// only a plain delete is left for Undo.
	if (prompt.kind === "ask") recordDeletion(repoPath, deleted);

	return { kind: "deleted", report: deletedReport(deleted) };
}

/** The worktree was opened in a tab while the question was on show. */
function refusedText(refused: TrunkError, prompt: DeletePrompt): string {
	if (refused.code !== "worktree_in_use" || prompt.kind !== "remove") {
		return refused.message;
	}

	return `the worktree at ${prompt.removal.path} is open in a tab: close it, then delete again, so nothing was removed`;
}

export function deletedReport(deleted: DeletedBranch): string {
	return `Deleted branch ${forDisplay(deleted.name, MAX_PATH_CHARS)} (was ${shortOid(deleted.tip)})`;
}

/** `lost` is null when the commits only this branch holds could not be
 *  counted. The count only informs the question, so it is asked without it. */
export function deletePrompt(
	branchName: BranchName,
	hold: BranchHold,
	lost: number | null,
): DeletePrompt {
	const branch = forDisplay(branchName, MAX_PATH_CHARS);
	const withLost = lost === null ? "" : lostText(lost);
	const unchecked =
		lost === null
			? " Trunk could not check whether another branch or tag contains its commits."
			: "";

	switch (hold.kind) {
		case "not_held":
			return {
				kind: "ask",
				message: `Delete branch '${branch}'${withLost}?${unchecked}`,
			};
		case "offer":
			return {
				kind: "remove",
				message: [
					`'${branch}' is checked out in the worktree at ${pathText(hold.path)}.`,
					"",
					`Remove that worktree and delete the branch${withLost}? This cannot be undone.${unchecked}`,
				],
				okLabel: "Remove Worktree and Delete",
				removal: { name: hold.name, path: hold.path, go_ahead: false },
			};
		case "warn":
			return {
				kind: "remove",
				message: [
					`'${branch}' is checked out in the worktree at ${pathText(hold.path)}, and removing it may lose work:`,
					"",
					...hold.reasons.map((reason) => `- ${riskText(reason)}`),
					"",
					`Remove it anyway and delete the branch${withLost}? This cannot be undone.${unchecked}`,
				],
				okLabel: "Remove Anyway and Delete",
				removal: { name: hold.name, path: hold.path, go_ahead: true },
			};
		case "refuse":
			return { kind: "refuse", message: refusalText(branch, hold) };
	}
}

function lostText(lost: number): string {
	if (lost === 0) return "";

	return ` with the ${plural(lost, "commit")} no other branch or tag contains`;
}

function riskText(risk: RemovalRisk): string {
	switch (risk.kind) {
		case "changes":
			return "It has uncommitted or untracked changes.";
		case "unchecked":
			return "Its changes could not be checked.";
		case "locked":
			return risk.reason === null
				? "It is locked."
				: `It is locked: ${forDisplay(risk.reason)}`;
		case "submodules":
			return "It contains submodules, whose commits may exist only there.";
	}
}

function refusalText(
	branch: string,
	hold: Extract<BranchHold, { kind: "refuse" }>,
): string {
	const paths = hold.paths.map(pathText);

	switch (hold.reason) {
		case "mismatched":
			return `Cannot delete '${branch}'. The worktree at ${paths.join(", ")} has it checked out, and its .git file does not point back at this repository, so Trunk will not remove it.`;
		case "several_holders":
			return `Cannot delete '${branch}'. More than one worktree uses it:\n\n${paths.map((path) => `- ${path}`).join("\n")}`;
		case "in_use":
			return `Cannot delete '${branch}' while the worktree at ${paths.join(", ")}, which has it checked out, is open in a tab. Close that tab, then delete again.`;
		case "checked_out":
			return `Cannot delete '${branch}' while the worktree at ${paths.join(", ")} has it checked out. Check out another branch there, then delete again.`;
		case "rebasing":
			return `Cannot delete '${branch}' while the worktree at ${paths.join(", ")} is rebasing it. Finish or abort the rebase there, then delete again.`;
		case "bisecting":
			return `Cannot delete '${branch}' while the worktree at ${paths.join(", ")} is bisecting from it. End the bisect there, then delete again.`;
		case "missing":
			return `Cannot delete '${branch}'. Git still counts it as used by the worktree at ${paths.join(", ")}, whose directory is missing.`;
	}
}

function pathText(path: string): string {
	return forDisplay(path, MAX_PATH_CHARS);
}
