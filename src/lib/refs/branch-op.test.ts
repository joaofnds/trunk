import { beforeEach, describe, expect, it } from "vitest";
import { FakeMessageEditor } from "../../__tests__/helpers/fake-message-editor.js";
import { LANDED } from "../../__tests__/helpers/outcomes.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { mergeBranch, rebaseBranch } from "./branch-op.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("merge_continue");
	host.seedResponse("rebase_branch", LANDED);
});

describe(mergeBranch, () => {
	it("merges the branch into the repository's own", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: new FakeMessageEditor("unused").open,
		});

		expect(host.sent("merge_branch_begin")).toEqual([
			{ path: "/repo", branch: "topic" },
		]);
	});

	it("opens no editor when the merge needs no commit message", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });

		const editor = new FakeMessageEditor("unused");
		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: editor.open,
		});

		expect(editor.opened).toEqual([]);
	});

	it("reports the failure when the merge is refused", async () => {
		host.refuses("merge_branch_begin", {
			code: "git_conflict",
			message: "would overwrite",
		});

		const editor = new FakeMessageEditor("unused");
		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: editor.open,
		});

		expect(errorsShown()).toEqual([
			"Could not merge the branch: would overwrite",
		]);
		expect(editor.opened).toEqual([]);
	});

	describe("when the merge is ready for its message", () => {
		beforeEach(() =>
			host.seedResponse("merge_branch_begin", {
				kind: "ready",
				message: "Merge topic",
			}),
		);

		it("commits it with the edited message", async () => {
			await mergeBranch({
				repoPath: "/repo",
				branch: "topic",
				openMessageEditor: new FakeMessageEditor("edited message").open,
			});

			expect(host.sent("merge_continue")).toEqual([
				{ path: "/repo", message: "edited message" },
			]);
		});

		it("leaves it in progress when the editor is cancelled", async () => {
			const editor = new FakeMessageEditor(null);
			await mergeBranch({
				repoPath: "/repo",
				branch: "topic",
				openMessageEditor: editor.open,
			});

			expect(editor.opened).toHaveLength(1);
			expect(host.sent("merge_continue")).toEqual([]);
		});
	});
});

describe(rebaseBranch, () => {
	it("rebases onto the target branch", async () => {
		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main" });

		expect(host.sent("rebase_branch")).toEqual([
			{ path: "/repo", ontoBranch: "main" },
		]);
	});

	it("reports the failure when the rebase is refused", async () => {
		host.refuses("rebase_branch", {
			code: "git_conflict",
			message: "unstaged changes",
		});

		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main" });

		expect(errorsShown()).toEqual([
			"Could not rebase the branch: unstaged changes",
		]);
	});
});
