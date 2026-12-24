import type { BranchName } from "../command-replies.js";
import { reportErrorToast } from "../error-report.js";
import { isTrunkError, safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import type { BranchRef } from "./shown-ref.js";

export const CHECKOUT_CONFLICT_MESSAGE =
	"Checking this out would overwrite your uncommitted changes. Commit them, or stage and stash them, first.";

/** How a checkout ended. A conflict is a refusal to overwrite uncommitted
 *  changes, which leaves the repository as it was. */
export type CheckoutOutcome = "checked-out" | "conflict" | "failed";

// Each tells the user how it ended, so a caller only decides what to show next.

export function checkOutRef(
	path: string,
	ref: BranchRef,
): Promise<CheckoutOutcome> {
	return ref.refType === "RemoteBranch"
		? checkOutRemoteBranch(path, ref.refName)
		: checkOutLocalBranch(path, ref.shown);
}

function checkOutLocalBranch(
	path: string,
	branchName: BranchName,
): Promise<CheckoutOutcome> {
	return reported("Checkout failed", async () => {
		await safeInvoke("checkout_branch", { path, branchName });

		return branchName;
	});
}

/** Checks out the local branch that follows the remote one, creating it when
 *  there is none. */
function checkOutRemoteBranch(
	path: string,
	remoteRef: string,
): Promise<CheckoutOutcome> {
	return reported("Checkout failed", () =>
		safeInvoke("checkout_remote_branch", { path, remoteRef }),
	);
}

export function checkOutDetached(
	path: string,
	{ oid, short_oid }: { oid: string; short_oid: string },
): Promise<CheckoutOutcome> {
	return reported("Checkout failed", async () => {
		await safeInvoke("checkout_commit", { path, oid });

		return short_oid;
	});
}

/** Starts a branch at a commit, or at HEAD when none is named, and checks it out. */
export function createBranch(
	path: string,
	{ name, fromOid }: { name: string; fromOid?: string },
): Promise<CheckoutOutcome> {
	return reported("Failed to create branch", async () => {
		await safeInvoke("create_branch", { path, name, fromOid });

		return name;
	});
}

/** Runs `checkOut`, which answers what is checked out once it is done. */
async function reported(
	failure: string,
	checkOut: () => Promise<string>,
): Promise<CheckoutOutcome> {
	try {
		showToast(`Checked out ${await checkOut()}`, "success");
		return "checked-out";
	} catch (e) {
		if (isTrunkError(e) && e.code === "dirty_workdir") {
			showToast(CHECKOUT_CONFLICT_MESSAGE, "error");
			return "conflict";
		}

		reportErrorToast(e, failure);
		return "failed";
	}
}
