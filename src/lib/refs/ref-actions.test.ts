import { beforeEach, describe, expect, it } from "vitest";
import {
	aBranchName,
	aRemoteName,
	aTagName,
} from "../../__tests__/helpers/git-names.js";
import {
	deleteRemoteTag,
	pushTag,
} from "../../__tests__/helpers/refs/tag-actions.js";
import {
	aFailureOf,
	failRemote,
	idleRemote,
	remoteRunning,
} from "../../__tests__/helpers/remote-state.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import type { CommandError } from "../command-replies.js";
import {
	deleteRemoteBranch,
	deleteTag,
	pushBranch,
	renameBranch,
	runTagAction,
} from "./ref-actions.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts(
		"delete_remote_branch",
		"delete_tag",
		"push_branch",
		"publish_branch",
		"rename_branch",
		"push_tag",
		"delete_remote_tag",
	);
	host.dialog.confirms();
});

describe(deleteRemoteBranch, () => {
	it("deletes the branch once the user agrees and says so", async () => {
		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			idleRemote(),
		);

		expect(host.sent("delete_remote_branch")).toEqual([
			{
				path: "/repo",
				branchName: "origin/topic",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Deleted remote branch origin/topic" },
		]);
	});

	it("shows the delete as the tab's running push until the remote answers", async () => {
		const remoteState = idleRemote();
		const reply = host.holdNextReply("delete_remote_branch");

		const deleting = deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			remoteState,
		);
		await reply.entered;
		const busyDuring = remoteState.running;
		reply.release();
		await deleting;

		expect(busyDuring).toBe("push");
		expect(remoteState.running).toBeNull();
	});

	it("leaves the branch alone while another remote operation runs", async () => {
		const remoteState = remoteRunning("pull");

		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			remoteState,
		);

		expect(host.requests).toEqual([]);
		expect(remoteState.running).toBe("pull");
		expect(toastsShown()).toEqual([
			{ kind: "error", message: "A remote operation is already running" },
		]);
	});

	it("asks nothing while another remote operation runs", async () => {
		const remoteState = remoteRunning("pull");

		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			remoteState,
		);

		expect(host.dialog.questions).toEqual([]);
	});

	it("leaves the branch when the user declines", async () => {
		host.dialog.dismisses();

		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			idleRemote(),
		);

		expect(host.requests).toEqual([]);
		expect(toastsShown()).toEqual([]);
	});

	it("asks with the name flattened, so it cannot add lines to the question", async () => {
		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/a\u2028b" },
			idleRemote(),
		);

		expect(host.dialog.questions[0]).toBe(
			"Delete remote branch 'origin/a\uFFFDb'? This will remove it from the remote.",
		);
	});

	it("reports in an error toast when the question cannot be asked", async () => {
		host.dialog.refuses("dialog plugin unavailable");

		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			idleRemote(),
		);

		expect(host.requests).toEqual([]);
		expect(toastsShown()).toEqual([
			{ kind: "error", message: "dialog plugin unavailable" },
		]);
	});

	it("reports what git said in an error toast when the delete fails", async () => {
		host.refuses("delete_remote_branch", {
			code: "remote_error",
			message: "fatal: the remote end hung up unexpectedly",
		});

		await deleteRemoteBranch(
			"/repo",
			{ branchName: "origin/topic" },
			idleRemote(),
		);

		expect(toastsShown()).toEqual([
			{
				kind: "error",
				message:
					"Could not delete origin/topic: the remote end hung up unexpectedly",
			},
		]);
	});
});

describe(deleteTag, () => {
	it("deletes the tag once the user agrees and says so", async () => {
		await deleteTag("/repo", aTagName("v1.0"));

		expect(host.sent("delete_tag")).toEqual([
			{
				path: "/repo",
				tagName: "v1.0",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Deleted tag v1.0" },
		]);
	});

	it("leaves the tag when the user declines", async () => {
		host.dialog.dismisses();

		await deleteTag("/repo", aTagName("v1.0"));

		expect(host.requests).toEqual([]);
		expect(toastsShown()).toEqual([]);
	});

	it("asks with the name flattened, so it cannot add lines to the question", async () => {
		await deleteTag("/repo", aTagName("v1\u202E0"));

		expect(host.dialog.questions[0]).toBe(
			"Delete tag 'v1\uFFFD0'? This cannot be undone.",
		);
	});

	it("reports in an error toast when the question cannot be asked", async () => {
		host.dialog.refuses("dialog plugin unavailable");

		await deleteTag("/repo", aTagName("v1.0"));

		expect(host.requests).toEqual([]);
		expect(toastsShown()).toEqual([
			{ kind: "error", message: "dialog plugin unavailable" },
		]);
	});

	it("reports what git said in an error toast when the delete fails", async () => {
		host.refuses("delete_tag", {
			code: "git_error",
			message: "tag not found",
		});

		await deleteTag("/repo", aTagName("v1.0"));

		expect(toastsShown()).toEqual([
			{ kind: "error", message: "Could not delete the tag: tag not found" },
		]);
	});
});

describe(pushBranch, () => {
	const untracked: CommandError = {
		code: "no_upstream",
		message: "feature does not track a branch on origin yet.",
	};

	it("pushes a branch that tracks a remote branch without asking", async () => {
		await pushBranch("/repo", aBranchName("feature"), idleRemote());

		expect(host.dialog.questions).toEqual([]);
		expect(host.sent("push_branch")).toEqual([
			{
				path: "/repo",
				branch: "feature",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Pushed feature" },
		]);
	});

	it("says so where the remote had every commit of the branch", async () => {
		host.seedResponse("push_branch", "nothing");

		await pushBranch("/repo", aBranchName("feature"), idleRemote());

		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Nothing to push from feature" },
		]);
	});

	it("asks before publishing a branch that tracks nothing", async () => {
		host.refuses("push_branch", untracked);

		await pushBranch("/repo", aBranchName("feature"), idleRemote());

		expect(host.dialog.questions).toEqual([
			"feature does not track a branch on origin yet. Push it there and track it?",
		]);
		expect(host.dialog.confirmButtons).toEqual(["Push and Track"]);
	});

	it("publishes the branch once the user agrees", async () => {
		host.refuses("push_branch", untracked);

		await pushBranch("/repo", aBranchName("feature"), idleRemote());

		expect(host.sent("publish_branch")).toEqual([
			{
				path: "/repo",
				branch: "feature",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Pushed feature" },
		]);
	});

	it("publishes nothing once the user declines", async () => {
		host.refuses("push_branch", untracked);
		host.dialog.dismisses();

		await pushBranch("/repo", aBranchName("feature"), idleRemote());

		expect(host.sent("publish_branch")).toEqual([]);
		expect(toastsShown()).toEqual([]);
	});

	it("keeps a standing push banner while it pushes another branch", async () => {
		const remoteState = idleRemote();
		const rejected: CommandError = {
			code: "non_fast_forward",
			message: "rejected",
		};
		await failRemote(remoteState, host, { kind: "push", error: rejected });

		await pushBranch("/repo", aBranchName("feature"), remoteState);

		expect(remoteState.notice).toEqual(aFailureOf("push", rejected));
	});
});

describe(renameBranch, () => {
	it("renames the branch to the trimmed name and says so", async () => {
		await renameBranch("/repo", {
			from: aBranchName("topic"),
			to: "  feature  ",
		});

		expect(host.sent("rename_branch")).toEqual([
			{
				path: "/repo",
				oldName: "topic",
				newName: "feature",
			},
		]);
		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Renamed branch to feature" },
		]);
	});

	it.each(["", "   ", "topic", "  topic  "])(
		"changes nothing when the name typed is %j",
		async (typed) => {
			await renameBranch("/repo", {
				from: aBranchName("topic"),
				to: typed,
			});

			expect(host.requests).toEqual([]);
		},
	);

	it("leaves a refused name to the form that asked for it", async () => {
		host.refuses("rename_branch", {
			code: "branch_exists",
			message: "A branch named 'feature' already exists",
		});

		const refusal = await renameBranch("/repo", {
			from: aBranchName("topic"),
			to: "feature",
		});

		expect(refusal).toEqual({
			field: "name",
			reason: "A branch named 'feature' already exists",
		});
		expect(toastsShown()).toEqual([]);
	});

	it("reports what git said in an error toast when the rename fails", async () => {
		host.refuses("rename_branch", {
			code: "git_error",
			message: "failed to write the config",
		});

		await renameBranch("/repo", {
			from: aBranchName("topic"),
			to: "feature",
		});

		expect(toastsShown()).toEqual([
			{
				kind: "error",
				message: "Could not rename the branch: failed to write the config",
			},
		]);
	});
});

describe(runTagAction, () => {
	it("pushes the tag to the remote it names", async () => {
		await pushTag();

		expect(host.sent("push_tag")).toEqual([
			{
				path: "/repo",
				remote: "origin",
				tagName: "v1.0",
			},
		]);
	});

	it("runs a tag push as the tab's running push", async () => {
		const remoteState = idleRemote();
		const reply = host.holdNextReply("push_tag");

		const pushing = pushTag(remoteState);
		await reply.entered;
		const busyDuring = remoteState.running;
		reply.release("something");
		await pushing;

		expect(busyDuring).toBe("push");
	});

	it("pushes a tag without asking", async () => {
		await pushTag();

		expect(host.dialog.questions).toEqual([]);
	});

	it("says the tag was pushed", async () => {
		await pushTag();

		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Pushed tag v1.0 to origin" },
		]);
	});

	it("says so where the remote had the tag", async () => {
		host.seedResponse("push_tag", "nothing");

		await pushTag();

		expect(toastsShown()).toEqual([
			{ kind: "success", message: "origin already has tag v1.0" },
		]);
	});

	it("says in the app's words that the remote has another tag of that name", async () => {
		host.refuses("push_tag", {
			code: "tag_exists",
			message: " ! [rejected] v1.0 -> v1.0 (already exists)",
		});

		await runTagAction(
			"/repo",
			aTagName("v1.0"),
			{ kind: "push", remote: aRemoteName("origin") },
			idleRemote(),
		);

		expect(toastsShown()).toEqual([
			{
				kind: "error",
				message:
					"Could not push tag v1.0 because the remote already has a different tag of this name. Delete it from the remote first to replace it.",
			},
		]);
	});

	it("asks before deleting the tag from a remote", async () => {
		await deleteRemoteTag();

		expect(host.dialog.questions[0]).toBe(
			"Delete tag 'v1.0' from origin? This will remove it from the remote.",
		);
	});

	it("deletes the tag from the remote once the user agrees", async () => {
		await deleteRemoteTag();

		expect(host.sent("delete_remote_tag")).toEqual([
			{
				path: "/repo",
				remote: "origin",
				tagName: "v1.0",
			},
		]);
	});

	it("says the tag was deleted from the remote", async () => {
		await deleteRemoteTag();

		expect(toastsShown()).toEqual([
			{ kind: "success", message: "Deleted tag v1.0 from origin" },
		]);
	});

	it("asks nothing and leaves the remote's tag while another remote operation runs", async () => {
		const remoteState = remoteRunning("pull");

		await runTagAction(
			"/repo",
			aTagName("v1.0"),
			{ kind: "delete_remote", remote: aRemoteName("origin") },
			remoteState,
		);

		expect(host.dialog.questions).toEqual([]);
		expect(host.requests).toEqual([]);
		expect(toastsShown()).toEqual([
			{ kind: "error", message: "A remote operation is already running" },
		]);
	});

	it("leaves the remote's tag when the user declines", async () => {
		host.dialog.dismisses();

		await runTagAction(
			"/repo",
			aTagName("v1.0"),
			{ kind: "delete_remote", remote: aRemoteName("origin") },
			idleRemote(),
		);

		expect(host.requests).toEqual([]);
		expect(toastsShown()).toEqual([]);
	});

	it("deletes the local tag and reports that a ref here changed", async () => {
		await runTagAction(
			"/repo",
			aTagName("v1.0"),
			{ kind: "delete" },
			idleRemote(),
		);

		expect(host.sent("delete_tag")).toEqual([
			{
				path: "/repo",
				tagName: "v1.0",
			},
		]);
	});
});
