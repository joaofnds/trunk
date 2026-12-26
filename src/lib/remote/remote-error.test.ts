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

	it("names the pull safety copy a cancelled pull kept", () => {
		const cancelled = new TrunkError({
			code: "cancelled",
			message: "Operation cancelled",
			pull_safety_copy: { kind: "kept", name: "Trunk: changes before pull" },
		});

		expect(remoteErrorMessage(cancelled, "pull")).toBe(
			"Operation cancelled. Trunk also kept a copy of your changes from before the pull in the stash, named “Trunk: changes before pull”.",
		);
	});
});
