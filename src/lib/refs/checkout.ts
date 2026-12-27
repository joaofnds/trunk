import type { BranchName } from "../command-replies.js";
import { type CouldNot, reportErrorToast } from "../error-report.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import type { BranchRef } from "./shown-ref.js";

export const CHECKOUT_CONFLICT_MESSAGE =
	"Checking this out would overwrite your uncommitted changes. Commit them, or stage and stash them, first.";

/** A conflict is a refusal to overwrite uncommitted changes, which leaves
 *  the repository as it was. */
type CheckoutOutcome = "checked-out" | "conflict" | "failed";

export function checkOutRef(
	path: string,
	ref: BranchRef,
): Promise<CheckoutOutcome> {
	return ref.refType === "RemoteBranch"
		? checkOutRemoteBranch(path, { remoteRef: ref.refName })
		: checkOutLocalBranch(path, ref.shown);
}

function checkOutLocalBranch(
	path: string,
	branchName: BranchName,
): Promise<CheckoutOutcome> {
	return reported("Could not check out the branch", async () => {
		await safeInvoke("checkout_branch", { path, branchName });

		return branchName;
	});
}

function checkOutRemoteBranch(
	path: string,
	{ remoteRef }: { readonly remoteRef: string },
): Promise<CheckoutOutcome> {
	return reported("Could not check out the branch", () =>
		safeInvoke("checkout_remote_branch", { path, remoteRef }),
	);
}

export function checkOutDetached(
	path: string,
	{ oid, short_oid }: { oid: string; short_oid: string },
): Promise<CheckoutOutcome> {
	return reported("Could not check out the commit", async () => {
		await safeInvoke("checkout_commit", { path, oid });

		return short_oid;
	});
}

export function createBranch(
	path: string,
	branch: { readonly name: string; readonly fromOid: string | null },
): Promise<CheckoutOutcome> {
	return reported("Could not create the branch", async () => {
		await safeInvoke("create_branch", { path, ...branch });

		return branch.name;
	});
}

async function reported(
	failure: CouldNot,
	checkOut: () => Promise<string>,
): Promise<CheckoutOutcome> {
	try {
		const name = await checkOut();
		showToast(`Checked out ${name}`, "success");
		return "checked-out";
	} catch (e) {
		if (e instanceof TrunkError && e.code === "dirty_workdir") {
			showToast(CHECKOUT_CONFLICT_MESSAGE, "error");
			return "conflict";
		}

		if (e instanceof TrunkError && e.code === "post_checkout_failed") {
			showToast(
				`Checked out, but the repository's post-checkout hook failed. ${e.message}`,
				"error",
			);
			return "checked-out";
		}

		reportErrorToast(e, failure);
		return "failed";
	}
}
