import { describe, expect, it } from "vitest";
import { aRemoteError } from "../../__tests__/helpers/remote/a-remote-error.js";
import { TrunkError } from "../trunk-error.js";
import { remoteErrorMessage, remoteErrorReport } from "./remote-error.js";

describe(remoteErrorMessage, () => {
	it.each([
		[
			"auth_failure",
			"Could not push because authentication failed. Check your SSH key or credential helper.",
		],
		[
			"remote_unreachable",
			"Could not push because the remote did not answer. Check your network connection.",
		],
		[
			"remote_not_found",
			"Could not push because the remote repository was not found. Check its address and your access to it.",
		],
		[
			"non_fast_forward",
			"Could not push because the remote has commits you don’t have locally",
		],
		[
			"push_lease_refused",
			"Could not push because the remote has commits you don’t have locally",
		],
		[
			"no_upstream",
			"Could not push because this branch has no upstream on the remote",
		],
		[
			"no_remote",
			"Could not push because this repository has no remote. Add one in a terminal with “git remote add origin” and its address.",
		],
		[
			"not_on_a_branch",
			"Could not push because you are not on a branch. Switch to one or create one here first.",
		],
		[
			"push_declined",
			"Could not push because a branch protection rule or a server-side hook on the remote refused it",
		],
		[
			"tag_exists",
			"Could not push because the remote already has a different tag of this name. Delete it from the remote first to replace it.",
		],
	] as const)("says why a push failed with %s", (code, expected) => {
		expect(remoteErrorMessage(aRemoteError(code), "Could not push")).toBe(
			expected,
		);
	});

	it("says how to go on from a pull that cannot fast-forward", () => {
		expect(
			remoteErrorMessage(aRemoteError("not_fast_forward"), "Could not pull"),
		).toBe(
			"Could not pull because this branch and the remote both have new commits. Pull with a merge or a rebase to bring them together.",
		);
	});

	// git 2.56's output for a push a pre-receive hook declined, as it reaches a
	// pipe: each "remote:" line that carries text padded with the spaces that
	// clear a terminal line, and a bare "remote: " where the hook printed an
	// empty line.
	it("follows a declined push with the reason the server gave", () => {
		const declined = aRemoteError(
			"push_declined",
			"remote: error: pushing to a protected branch is not allowed        \nremote: \nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)\nerror: failed to push some refs to '../remote.git'",
		);

		expect(remoteErrorMessage(declined, "Could not push")).toBe(
			"Could not push because a branch protection rule or a server-side hook on the remote refused it\nerror: pushing to a protected branch is not allowed",
		);
	});

	it("shows the last of the server's lines that overwrite each other", () => {
		const declined = aRemoteError(
			"push_declined",
			"remote: checking 1 of 2        \rremote: checking 2 of 2        \nremote: error: refused        \nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)",
		);

		expect(remoteErrorMessage(declined, "Could not push")).toBe(
			"Could not push because a branch protection rule or a server-side hook on the remote refused it\nchecking 2 of 2\nerror: refused",
		);
	});

	it("gives git's own words where only git knows what went wrong", () => {
		const failed = aRemoteError("remote_error", "fatal: bad object HEAD");

		expect(remoteErrorMessage(failed, "Could not fetch")).toBe(
			"Could not fetch: bad object HEAD",
		);
	});

	it("lets a sentence of Trunk's own stand alone", () => {
		const changed = aRemoteError(
			"push_target_changed",
			"You confirmed a push of main to origin, but it would now push main to fork. Nothing was pushed.",
		);

		expect(remoteErrorMessage(changed, "Could not push")).toBe(
			"You confirmed a push of main to origin, but it would now push main to fork. Nothing was pushed.",
		);
	});

	it("names the pull safety copy a cancelled pull kept", () => {
		const cancelled = new TrunkError({
			code: "cancelled",
			message: "Operation cancelled",
			pull_safety_copy: { kind: "kept", name: "Trunk: changes before pull" },
		});

		expect(remoteErrorMessage(cancelled, "Could not pull")).toBe(
			"Operation cancelled. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”.",
		);
	});
});

describe(remoteErrorReport, () => {
	const FAILED = "Could not finish the push from trunk after its tab closed";

	it("joins what failed to its cause", () => {
		expect(remoteErrorReport(aRemoteError("remote_unreachable"), FAILED)).toBe(
			`${FAILED} because the remote did not answer. Check your network connection.`,
		);
	});

	it("joins what failed to git's own words", () => {
		const failed = aRemoteError("remote_error", "fatal: bad object HEAD");

		expect(remoteErrorReport(failed, FAILED)).toBe(
			`${FAILED}: bad object HEAD`,
		);
	});

	it("says what failed before a sentence of Trunk's own", () => {
		const cancelled = aRemoteError("cancelled", "Operation cancelled");

		expect(remoteErrorReport(cancelled, FAILED)).toBe(
			`${FAILED}. Operation cancelled`,
		);
	});
});
