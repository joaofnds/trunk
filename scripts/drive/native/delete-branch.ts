import { realpathSync } from "node:fs";
import type { Instance } from "../client.js";
import { check } from "../scenario.js";
import { git, type Repositories } from "./repositories.js";

/** Delete, chosen from the context menu of a branch a linked worktree is
 *  rebasing, names that worktree in a refusal. Deleting a spare branch opens a
 *  native confirmation to cancel. */
export async function deleteBranches(
	app: Instance,
	{ repo, worktree }: Repositories,
): Promise<void> {
	await refuseTheRebasingBranch(app, {
		repo,
		worktree: realpathSync(worktree),
	});
	await cancelTheSpareBranch(app, repo);
}

async function refuseTheRebasingBranch(
	app: Instance,
	{ repo, worktree }: { readonly repo: string; readonly worktree: string },
): Promise<void> {
	await chooseDelete(app, "feature");

	const refusal = `Cannot delete 'feature' while the worktree at ${worktree} is rebasing it.`;
	await app.until(
		`[...document.querySelectorAll('[role="status"]')].some(node => node.textContent.includes(${JSON.stringify(refusal)}))`,
	);
	check(holds(repo, { branch: "feature" }), {
		ok: "Delete identifies the rebasing worktree and leaves its branch",
		failure: "Delete removed the branch held by the rebase",
	});
}

async function cancelTheSpareBranch(
	app: Instance,
	repo: string,
): Promise<void> {
	await chooseDelete(app, "spare");

	const alert = await app.request({ op: "alert" });
	const dialog = asDialog(alert);
	check(
		dialog.texts.some((text) => text.includes("spare")) &&
			dialog.buttons.includes("Delete"),
		{
			ok: "Delete asks for confirmation for the unheld branch",
			failure: `the dialog showed ${JSON.stringify(dialog)}`,
		},
	);
	await app.request({ op: "press", button: "Cancel" });
	check(holds(repo, { branch: "spare" }), {
		ok: "Cancel leaves the branch in place",
		failure: "Cancel removed the spare branch",
	});
}

async function chooseDelete(app: Instance, branch: string): Promise<void> {
	await app.hook("context", {
		role: "button",
		name: branch,
		within: "complementary",
	});
	await app.hook("choose", "Delete");
}

function holds(repo: string, { branch }: { readonly branch: string }): boolean {
	return git(repo, "branch", "--list", branch) !== "";
}

interface Dialog {
	readonly texts: readonly string[];
	readonly buttons: readonly string[];
}

/** The alert request's answer, checked to carry the dialog's texts and button
 *  titles, so a changed reply fails by name rather than mid-check. */
function asDialog(reply: unknown): Dialog {
	const { texts, buttons } = (reply ?? {}) as Partial<
		Record<keyof Dialog, unknown>
	>;
	if (!isStrings(texts) || !isStrings(buttons)) {
		throw new Error(`the alert request answered ${JSON.stringify(reply)}`);
	}
	return { texts, buttons };
}

function isStrings(value: unknown): value is string[] {
	return (
		Array.isArray(value) && value.every((item) => typeof item === "string")
	);
}
