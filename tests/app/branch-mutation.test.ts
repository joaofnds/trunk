import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import { commitElsewhere, MADE_ELSEWHERE } from "./drivers/commit-elsewhere.js";
import { git } from "./harness/git.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor, waitForSome } from "./harness/wait.js";
import { TWO_COMMITS } from "./histories/held-branch.js";

describe("branch mutation", () => {
	afterEach(teardown);

	it("creates a branch onto the graph and deletes it through the confirmation", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await app.repo.open();

		await app.branches.create("feature");

		await waitFor("the feature pill", () =>
			app.refPills.labels().includes("feature"),
		);
		expect(app.refPills.labels()).toContain("feature");
		await waitFor(
			"the checkout of feature",
			() => app.branches.headBranch() === "feature",
		);

		await app.branches.checkout("main");
		await waitFor(
			"the checkout of main",
			() => app.branches.headBranch() === "main",
		);

		app.dialog.confirms();
		await app.branches.contextMenu("feature");
		app.contextMenu.choose("Delete");

		await waitFor(
			"the feature branch to go",
			() => !app.branches.lists("feature"),
		);
		await waitFor(
			"the feature pill to go",
			() => !app.refPills.labels().includes("feature"),
		);
	});

	it("names the commits a delete loses and the tip it deleted", async () => {
		const app = await setup({
			repo: {
				steps: [
					...TWO_COMMITS.steps,
					{ step: "branch", name: "feature" },
					{ step: "checkout", name: "feature" },
					{ step: "file", path: "f.txt", content: "f" },
					{ step: "commit", message: "F1" },
					{ step: "checkout", name: "main" },
				],
			},
		});
		await app.repo.open();

		app.dialog.confirms();
		await app.branches.contextMenu("feature");
		app.contextMenu.choose("Delete");

		await expect(
			waitFor("the delete report", () => app.toasts().at(0)),
		).resolves.toMatch(/^Deleted branch feature \(was [0-9a-f]{7}\)$/);
		expect(app.dialog.shown).toEqual([
			"Delete branch 'feature' with the 1 commit no other branch or tag contains?",
		]);
	});

	it("asks before a checkout leaves a commit on no branch", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		git(app.repo.path, ["switch", "--quiet", "--detach"]);
		commitElsewhere(app);
		await app.repo.open();

		await app.branches.checkout("main");

		await waitFor("the question", () => app.dialog.shown.length > 0);
		expect(app.dialog.shown).toEqual([
			"1 commit here is on no branch or tag, and checking out 'main' leaves it behind. To keep it, create a branch here first.",
		]);
		await app.settled();
		expect(git(app.repo.path, ["log", "-1", "--format=%s"]).trim()).toBe(
			MADE_ELSEWHERE,
		);
	});

	it("names the commit HEAD is detached at until a branch is created there", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		git(app.repo.path, ["switch", "--quiet", "--detach"]);
		const head = git(app.repo.path, ["rev-parse", "--short=7", "HEAD"]).trim();
		await app.repo.open();
		await waitFor("the detached row", () =>
			app.branches.lists(`Detached at ${head}`),
		);

		await app.staging.createBranchWhereNoneIs("rescue");

		await waitFor(
			"the checkout of rescue",
			() => app.branches.headBranch() === "rescue",
		);
		expect(app.branches.lists("Detached at")).toBe(false);
	});

	it("puts a deleted branch back with its upstream on Undo, and Redo deletes it again", async () => {
		const app = await setup({
			repo: {
				steps: [
					...TWO_COMMITS.steps,
					{ step: "remote", name: "origin" },
					{ step: "branch", name: "feature" },
					{ step: "push", remote: "origin", branch: "feature" },
					{ step: "trackUpstream", remote: "origin", branch: "feature" },
					{ step: "checkout", name: "main" },
				],
			},
		});
		const upstream = () =>
			git(app.repo.path, ["config", "--get", "branch.feature.merge"]).trim();
		await app.repo.open();
		app.dialog.confirms();
		await app.branches.contextMenu("feature");
		app.contextMenu.choose("Delete");
		await waitFor(
			"the feature branch to go",
			() => !app.branches.lists("feature"),
		);

		await app.toolbar.undo();

		await waitFor("the feature branch to come back", () =>
			app.branches.lists("feature"),
		);
		expect(upstream()).toBe("refs/heads/feature");

		await app.toolbar.redo();

		await waitFor(
			"the feature branch to go again",
			() => !app.branches.lists("feature"),
		);
	});

	it("brings an edit along to the branch it was in the way of", async () => {
		const app = await setup({
			repo: {
				steps: [
					{ step: "file", path: "a.txt", content: "1\n2\n3\n4\n5\n" },
					{ step: "commit", message: "First" },
					{ step: "branch", name: "feature" },
					{ step: "checkout", name: "feature" },
					{ step: "file", path: "a.txt", content: "1\n2\n3\n4\nfeature\n" },
					{ step: "commit", message: "Second" },
					{ step: "checkout", name: "main" },
				],
			},
		});
		await app.repo.open();
		writeFileSync(join(app.repo.path, "a.txt"), "edit\n2\n3\n4\n5\n");
		app.dialog.confirms();

		await app.branches.checkout("feature");

		await waitFor(
			"the checkout of feature",
			() => app.branches.headBranch() === "feature",
		);
		expect(readFileSync(join(app.repo.path, "a.txt"), "utf8")).toBe(
			"edit\n2\n3\n4\nfeature\n",
		);
		expect(git(app.repo.path, ["stash", "list"])).toBe("");
	});

	it("creates a branch over an uncommitted edit and carries the edit onto it", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await app.repo.open();
		writeFileSync(join(app.repo.path, "c1.txt"), "edited");
		await app.events.externalChange(app.repo.path);
		app.elapse();

		await app.branches.create("feature");

		await waitFor(
			"the checkout of feature",
			() => app.branches.headBranch() === "feature",
		);
		await app.staging.open();
		await expect(
			waitForSome("the edit in the unstaged list", () =>
				app.staging.unstagedFiles(),
			),
		).resolves.toEqual(["M c1.txt"]);
		expect(readFileSync(join(app.repo.path, "c1.txt"), "utf8")).toBe("edited");
	});

	it("checks out a remote branch double-clicked in the sidebar", async () => {
		const app = await setup({
			repo: {
				steps: [
					...TWO_COMMITS.steps,
					{ step: "remote", name: "origin" },
					{ step: "branch", name: "topic" },
					{ step: "push", remote: "origin", branch: "topic" },
					{ step: "checkout", name: "main" },
				],
			},
		});
		await app.repo.open();

		await app.branches.checkoutRemote("topic");

		await waitFor(
			"the checkout of topic",
			() => app.branches.headBranch() === "topic",
		);
	});
});
