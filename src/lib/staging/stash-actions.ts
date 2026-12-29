import { SvelteSet } from "svelte/reactivity";
import type { Outcome } from "../command-replies.js";
import { ask } from "../dialog.js";
import { forDisplay } from "../display-text.js";
import { reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";

// The toolbar, the commit form and the sidebar all stash, and a second stash
// started while one is being made finds nothing left and reports a failure.
const stashingIn = new SvelteSet<string>();

export function isStashing(repoPath: string): boolean {
	return stashingIn.has(repoPath);
}

export async function saveStash(
	repoPath: string,
	{ message }: { readonly message: string },
): Promise<boolean> {
	if (stashingIn.has(repoPath)) return false;

	stashingIn.add(repoPath);
	try {
		await safeInvoke("stash_save", { path: repoPath, message });
	} catch (error) {
		reportErrorToast(error, "Could not create the stash");
		return false;
	} finally {
		stashingIn.delete(repoPath);
	}

	showToast("Stash created", "success");

	return true;
}

export async function popStash(
	repoPath: string,
	{ oid }: { readonly oid: string },
): Promise<void> {
	let popped: Outcome;
	try {
		popped = await safeInvoke("stash_pop", { path: repoPath, oid });
	} catch (error) {
		reportErrorToast(error, "Could not pop the stash");
		return;
	}

	if (popped.kind === "stopped") {
		showToast(
			"Stash applied with conflicts. Resolve conflicts before continuing. Note: stash was NOT removed.",
			"error",
			{ repositoryPath: repoPath },
		);
		return;
	}

	showToast("Stash popped", "success");
}

// A second Pop pressed while the first runs would pop the next stash, which is
// not what the user asked for.
const poppingIn = new SvelteSet<string>();

export function isPopping(repoPath: string): boolean {
	return poppingIn.has(repoPath);
}

export async function popLatestStash(repoPath: string): Promise<void> {
	if (poppingIn.has(repoPath)) return;

	poppingIn.add(repoPath);
	try {
		const stashes = await safeInvoke("list_stashes", { path: repoPath });
		const latest = stashes.at(0);
		if (latest) await popStash(repoPath, { oid: latest.oid });
		else showToast("No stash to pop", "error", { repositoryPath: repoPath });
	} catch (error) {
		reportErrorToast(error, "Could not read the stashes");
	} finally {
		poppingIn.delete(repoPath);
	}
}

export async function applyStash(
	repoPath: string,
	{ oid }: { readonly oid: string },
): Promise<void> {
	let applied: Outcome;
	try {
		applied = await safeInvoke("stash_apply", { path: repoPath, oid });
	} catch (error) {
		reportErrorToast(error, "Could not apply the stash");
		return;
	}

	if (applied.kind === "stopped") {
		showToast(
			"Stash applied with conflicts. Resolve conflicts before continuing",
			"error",
			{ repositoryPath: repoPath },
		);
		return;
	}

	showToast("Stash applied", "success");
}

export async function dropStash(
	repoPath: string,
	stash: { oid: string; message: string },
): Promise<void> {
	try {
		const confirmed = await ask(
			`Drop stash "${forDisplay(stash.message)}"? This cannot be undone.`,
			{ title: "Drop Stash", kind: "warning", okLabel: "Drop" },
		);
		if (!confirmed) return;

		await safeInvoke("stash_drop", { path: repoPath, oid: stash.oid });
	} catch (error) {
		reportErrorToast(error, "Could not drop the stash");
		return;
	}

	showToast("Stash dropped", "success");
}
