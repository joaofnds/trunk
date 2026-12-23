import { beforeEach, describe, expect, it, vi } from "vitest";
import { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { mergeBranch, rebaseBranch } from "./branch-op.js";
import { _resetToasts, toasts } from "./toast.svelte.js";

let host: RepositoryReadHost;

function errorMessages(): string[] {
	return toasts.items.filter((t) => t.kind === "error").map((t) => t.message);
}

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("merge_continue", "rebase_branch");
	_resetToasts();
});

describe("mergeBranch", () => {
	it("sends the repo path and the branch to merge_branch_begin", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });

		await mergeBranch({ repoPath: "/repo", branch: "topic" });

		expect(host.sent("merge_branch_begin")).toEqual([
			{
				path: "/repo",
				branch: "topic",
			},
		]);
	});

	it("opens no editor when the merge needs no commit message", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });
		const openMessageEditor = vi.fn();

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor,
		});

		expect(openMessageEditor).not.toHaveBeenCalled();
	});

	it("routes the edited message to merge_continue when the merge is ready", async () => {
		host.seedResponse("merge_branch_begin", {
			kind: "ready",
			message: "Merge topic",
		});

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: () => Promise.resolve("edited message"),
		});

		expect(host.sent("merge_continue")).toEqual([
			{
				path: "/repo",
				message: "edited message",
			},
		]);
	});

	it("leaves the merge in progress when the editor is cancelled", async () => {
		host.seedResponse("merge_branch_begin", {
			kind: "ready",
			message: "Merge topic",
		});
		const onDone = vi.fn();

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: () => Promise.resolve(null),
			onDone,
		});

		expect(host.sent("merge_continue")).toEqual([]);
		expect(onDone).not.toHaveBeenCalled();
	});

	it("runs onDone after a merge that needed no editor", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });
		const onDone = vi.fn();

		await mergeBranch({ repoPath: "/repo", branch: "topic", onDone });

		expect(onDone).toHaveBeenCalledTimes(1);
	});

	it("reports the failure and skips onDone when the merge rejects", async () => {
		host.refuses("merge_branch_begin", {
			code: "git_conflict",
			message: "would overwrite",
		});
		const onDone = vi.fn();

		await mergeBranch({ repoPath: "/repo", branch: "topic", onDone });

		expect(errorMessages()).toEqual(["would overwrite"]);
		expect(onDone).not.toHaveBeenCalled();
	});
});

describe("rebaseBranch", () => {
	it("sends the repo path and the target branch to rebase_branch", async () => {
		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main" });

		expect(host.sent("rebase_branch")).toEqual([
			{
				path: "/repo",
				ontoBranch: "main",
			},
		]);
	});

	it("runs onDone after the rebase", async () => {
		const onDone = vi.fn();

		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main", onDone });

		expect(onDone).toHaveBeenCalledTimes(1);
	});

	it("reports the failure and skips onDone when the rebase rejects", async () => {
		host.refuses("rebase_branch", {
			code: "git_conflict",
			message: "unstaged changes",
		});
		const onDone = vi.fn();

		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main", onDone });

		expect(errorMessages()).toEqual(["unstaged changes"]);
		expect(onDone).not.toHaveBeenCalled();
	});
});
