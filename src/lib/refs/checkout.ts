import type { BranchName } from "../command-replies.js";
import {
	type CouldNot,
	reportErrorToast,
	showFailure,
} from "../error-report.js";
import type { FieldRefusal } from "../form-request.js";
import { safeInvoke } from "../invoke.js";
import { showToast } from "../toast.svelte.js";
import { TrunkError } from "../trunk-error.js";
import { agreesToDetach, agreesToLeave } from "./leaving-head.js";
import { refusedName } from "./refused-name.js";
import type { BranchRef, RemoteBranchRef } from "./shown-ref.js";

/** A declined checkout never started. */
type CheckoutOutcome = "checked-out" | "declined" | "failed";

export function checkOutRef(
	path: string,
	ref: BranchRef,
): Promise<CheckoutOutcome> {
	return ref.refType === "RemoteBranch"
		? checkOutRemoteBranch(path, ref)
		: checkOutLocalBranch(path, ref.shown);
}

function checkOutLocalBranch(
	path: string,
	branchName: BranchName,
): Promise<CheckoutOutcome> {
	return reported("Could not check out the branch", async () => {
		const agreed = await agreesToLeave(path, { shown: branchName, oid: null });
		if (!agreed) return null;

		await safeInvoke("checkout_branch", { path, branchName });

		return branchName;
	});
}

function checkOutRemoteBranch(
	path: string,
	{ refName: remoteRef, shown }: RemoteBranchRef,
): Promise<CheckoutOutcome> {
	return reported("Could not check out the branch", async () => {
		const agreed = await agreesToLeave(path, { shown, oid: null });
		if (!agreed) return null;

		return safeInvoke("checkout_remote_branch", { path, remoteRef });
	});
}

export function checkOutDetached(
	path: string,
	{ oid, short_oid }: { oid: string; short_oid: string },
): Promise<CheckoutOutcome> {
	return reported("Could not check out the commit", async () => {
		const agreed = await agreesToDetach(path, { shown: short_oid, oid });
		if (!agreed) return null;

		await safeInvoke("checkout_commit", { path, oid });

		return short_oid;
	});
}

export async function createBranch(
	path: string,
	{ name, fromOid }: { readonly name: string; readonly fromOid: string | null },
): Promise<CheckoutOutcome | FieldRefusal> {
	try {
		if (fromOid !== null) {
			const agreed = await agreesToLeave(path, { shown: name, oid: fromOid });
			if (!agreed) return "declined";
		}

		await safeInvoke("create_branch", { path, name, fromOid });

		return checkedOut(name);
	} catch (e) {
		return refusedName(e) ?? failed(e, "Could not create the branch");
	}
}

async function reported(
	failure: CouldNot,
	checkOut: () => Promise<string | null>,
): Promise<CheckoutOutcome> {
	try {
		const name = await checkOut();
		return name === null ? "declined" : checkedOut(name);
	} catch (e) {
		return failed(e, failure);
	}
}

function checkedOut(name: string): CheckoutOutcome {
	showToast(`Checked out ${name}`, "success");

	return "checked-out";
}

function failed(e: unknown, failure: CouldNot): CheckoutOutcome {
	if (e instanceof TrunkError && e.code === "post_checkout_failed") {
		showFailure(
			`Checked out, but the repository's post-checkout hook failed. ${e.message}`,
			e,
		);
		return "checked-out";
	}

	reportErrorToast(e, failure);
	return "failed";
}
