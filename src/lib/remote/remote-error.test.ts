import { describe, expect, it } from "vitest";
import type { ErrorCode } from "../command-replies.js";
import { TrunkError } from "../trunk-error.js";
import { remoteErrorMessage } from "./remote-error.js";

function err(code: ErrorCode, message = "raw git stderr"): TrunkError {
	return new TrunkError({ code, message });
}

describe("remoteErrorMessage", () => {
	it.each([
		[
			"auth_failure",
			"Authentication failed. Check your SSH key or credential helper",
		],
		[
			"non_fast_forward",
			"Push rejected because the remote has commits you don’t have locally",
		],
		["no_upstream", "This branch has no upstream on the remote"],
		[
			"push_declined",
			"The remote refused this push because a branch protection rule or a server-side hook rejected it",
		],
		[
			"push_lease_refused",
			"Push rejected because the remote has commits you don’t have locally",
		],
	] as const)("describes %s", (code, expected) => {
		expect(remoteErrorMessage(err(code), "push")).toBe(expected);
	});

	it("says a stopped rebase in its own words, not git's", () => {
		const message = remoteErrorMessage(
			err(
				"rebase_conflict",
				'Rebasing (1/1) error: could not apply a3d06e5... hint: run "git rebase --continue".',
			),
			"pull",
		);

		expect(message).toBe(
			"Pulled with rebase and stopped on a conflict. Resolve the conflicted files, then continue the rebase",
		);
		expect(message).not.toContain("hint:");
	});

	it("says a stopped merge in its own words, not git's", () => {
		const message = remoteErrorMessage(
			err(
				"merge_conflict",
				"CONFLICT (content): Merge conflict in file.txt\nAutomatic merge failed; fix conflicts and then commit the result.",
			),
			"pull",
		);

		expect(message).toBe(
			"Pulled with a merge and stopped on a conflict. Resolve the conflicted files, then commit the merge",
		);
	});

	// git 2.56's output for a push a pre-receive hook declined, as it reaches a
	// pipe: each "remote:" line that carries text padded with the spaces that
	// clear a terminal line, and a bare "remote: " where the hook printed an
	// empty line.
	it("follows a declined push with the reason the server gave", () => {
		const declined = err(
			"push_declined",
			"remote: error: pushing to a protected branch is not allowed        \nremote: \nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)\nerror: failed to push some refs to '../remote.git'",
		);

		expect(remoteErrorMessage(declined, "push")).toBe(
			"The remote refused this push because a branch protection rule or a server-side hook rejected it\nerror: pushing to a protected branch is not allowed",
		);
	});

	it("shows the last of the server's lines that overwrite each other", () => {
		const declined = err(
			"push_declined",
			"remote: checking 1 of 2        \rremote: checking 2 of 2        \nremote: error: refused        \nTo ../remote.git\n ! [remote rejected] main -> main (pre-receive hook declined)",
		);

		expect(remoteErrorMessage(declined, "push")).toBe(
			"The remote refused this push because a branch protection rule or a server-side hook rejected it\nchecking 2 of 2\nerror: refused",
		);
	});

	it("passes an unrecognised failure through unchanged", () => {
		expect(
			remoteErrorMessage(err("remote_error", "ssh: no route"), "fetch"),
		).toBe("ssh: no route");
	});

	it.each([
		["non_fast_forward", "fetch"],
		["non_fast_forward", "pull"],
		["push_lease_refused", "fetch"],
	] as const)("does not blame a push for %s reported by %s", (code, kind) => {
		expect(remoteErrorMessage(err(code), kind)).not.toContain("Push");
	});

	it("names the pull safety copy a stopped pull kept", () => {
		const stopped = new TrunkError({
			code: "rebase_conflict",
			message: "raw git stderr",
			pull_safety_copy: { kind: "kept", name: "Trunk: changes before pull" },
		});

		expect(remoteErrorMessage(stopped, "pull")).toMatch(
			/continue the rebase\. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”\.$/,
		);
	});

	it("says a pull ran without its safety copy, and why", () => {
		const finished = new TrunkError({
			code: "pull_without_copy",
			message: "The pull finished.",
			pull_safety_copy: {
				kind: "not_saved",
				why: "failed to lock file 'refs/stash.lock' for writing: ",
			},
		});

		expect(remoteErrorMessage(finished, "pull")).toBe(
			"The pull finished. Trunk could not save a copy of your changes before the pull: failed to lock file 'refs/stash.lock' for writing",
		);
	});

	it("ends a sentence once before naming the copy", () => {
		const finished = new TrunkError({
			code: "pull_kept_copy",
			message: "The pull finished.\n",
			pull_safety_copy: { kind: "kept", name: "Trunk: changes before pull" },
		});

		expect(remoteErrorMessage(finished, "pull")).toBe(
			"The pull finished. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”.",
		);
	});
});
