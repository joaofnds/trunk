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
import { bringingEditsAlong } from "./edits-in-the-way.js";
import { agreesToDetach, agreesToLeave } from "./leaving-head.js";
import { refusedName } from "./refused-name.js";
import type { BranchRef, RemoteBranchRef } from "./shown-ref.js";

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

		return bringingEditsAlong(branchName, async (editsInTheWay) => {
			await safeInvoke("checkout_branch", { path, branchName, editsInTheWay });

			return branchName;
		});
	});
}

function checkOutRemoteBranch(
	path: string,
	{ refName: remoteRef, shown }: RemoteBranchRef,
): Promise<CheckoutOutcome> {
	return reported("Could not check out the branch", async () => {
		const agreed = await agreesToLeave(path, { shown, oid: null });
		if (!agreed) return null;

		return bringingEditsAlong(shown, (editsInTheWay) =>
			safeInvoke("checkout_remote_branch", { path, remoteRef, editsInTheWay }),
		);
	});
}

export function checkOutDetached(
	path: string,
	{ oid, short_oid }: { oid: string; short_oid: string },
): Promise<CheckoutOutcome> {
	return reported("Could not check out the commit", async () => {
		const agreed = await agreesToDetach(path, { shown: short_oid, oid });
		if (!agreed) return null;

		return bringingEditsAlong(short_oid, async (editsInTheWay) => {
			await safeInvoke("checkout_commit", { path, oid, editsInTheWay });

			return short_oid;
		});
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

		const created = await bringingEditsAlong(name, async (editsInTheWay) => {
			await safeInvoke("create_branch", { path, name, fromOid, editsInTheWay });

			return name;
		});

		return created === null ? "declined" : checkedOut(created);
	} catch (error) {
		return refusedName(error) ?? failed(error, "Could not create the branch");
	}
}

async function reported(
	failure: CouldNot,
	checkOut: () => Promise<string | null>,
): Promise<CheckoutOutcome> {
	try {
		const name = await checkOut();
		return name === null ? "declined" : checkedOut(name);
	} catch (error) {
		return failed(error, failure);
	}
}

function checkedOut(name: string): CheckoutOutcome {
	showToast(`Checked out ${name}`, "success");

	return "checked-out";
}

function failed(error: unknown, failure: CouldNot): CheckoutOutcome {
	if (error instanceof TrunkError && error.code === "autostash_conflict") {
		showFailure(error.message, error);
		return "checked-out";
	}

	if (error instanceof TrunkError && error.code === "post_checkout_failed") {
		showFailure(
			`Checked out, but the repository's post-checkout hook failed. ${error.message}`,
			error,
		);
		return "checked-out";
	}

	reportErrorToast(error, failure);

	return "failed";
}
