import { beforeEach, describe, expect, it } from "vitest";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { mergeBranch, rebaseBranch } from "./branch-op.js";

let host: RepositoryReadHost;
let steps: string[];
const onDone = () => void steps.push("done");

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
	host.accepts("merge_continue", "rebase_branch");
	steps = [];
});

/** An editor of the merge's message that answers with `message`. */
const editorAnswering = (message: string | null) => () => {
	steps.push("editor");
	return Promise.resolve(message);
};

describe(mergeBranch, () => {
	it("merges the branch into the repository's own", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: editorAnswering("unused"),
		});

		expect(host.sent("merge_branch_begin")).toEqual([
			{ path: "/repo", branch: "topic" },
		]);
	});

	it("is done without an editor when the merge needs no commit message", async () => {
		host.seedResponse("merge_branch_begin", { kind: "fast_forwarded" });

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: editorAnswering("unused"),
			onDone,
		});

		expect(steps).toEqual(["done"]);
	});

	it("reports the failure and is not done when the merge is refused", async () => {
		host.refuses("merge_branch_begin", {
			code: "git_conflict",
			message: "would overwrite",
		});

		await mergeBranch({
			repoPath: "/repo",
			branch: "topic",
			openMessageEditor: editorAnswering("unused"),
			onDone,
		});

		expect(errorsShown()).toEqual(["would overwrite"]);
		expect(steps).toEqual([]);
	});

	describe("when the merge is ready for its message", () => {
		beforeEach(() =>
			host.seedResponse("merge_branch_begin", {
				kind: "ready",
				message: "Merge topic",
			}),
		);

		it("commits it with the edited message, and is done", async () => {
			await mergeBranch({
				repoPath: "/repo",
				branch: "topic",
				openMessageEditor: editorAnswering("edited message"),
				onDone,
			});

			expect(host.sent("merge_continue")).toEqual([
				{ path: "/repo", message: "edited message" },
			]);
			expect(steps).toEqual(["editor", "done"]);
		});

		it("leaves it in progress when the editor is cancelled", async () => {
			await mergeBranch({
				repoPath: "/repo",
				branch: "topic",
				openMessageEditor: editorAnswering(null),
				onDone,
			});

			expect(host.sent("merge_continue")).toEqual([]);
			expect(steps).toEqual(["editor"]);
		});
	});
});

describe(rebaseBranch, () => {
	it("rebases onto the target branch, and is done", async () => {
		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main", onDone });

		expect(host.sent("rebase_branch")).toEqual([
			{ path: "/repo", ontoBranch: "main" },
		]);
		expect(steps).toEqual(["done"]);
	});

	it("reports the failure and is not done when the rebase is refused", async () => {
		host.refuses("rebase_branch", {
			code: "git_conflict",
			message: "unstaged changes",
		});

		await rebaseBranch({ repoPath: "/repo", ontoBranch: "main", onDone });

		expect(errorsShown()).toEqual(["unstaged changes"]);
		expect(steps).toEqual([]);
	});
});
