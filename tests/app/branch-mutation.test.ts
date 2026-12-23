import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";
import type { RepoSpec } from "./harness/host-client.js";
import { setup, teardown } from "./harness/index.js";
import { waitFor } from "./harness/wait.js";

const TWO_COMMITS: RepoSpec = {
	steps: [
		{ step: "file", path: "c1.txt", content: "1" },
		{ step: "commit", message: "C1" },
		{ step: "file", path: "c2.txt", content: "2" },
		{ step: "commit", message: "C2" },
	],
};

describe("branch mutation", () => {
	afterEach(teardown);

	it("creates a branch onto the graph and deletes it through the confirmation", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await app.repo.open();

		await app.branches.create("feature");

		await expect(
			waitFor("the feature pill", () => {
				const pills = app.repo.refPills();
				return pills.includes("feature") ? pills : null;
			}),
		).resolves.toContain("feature");
		await waitFor("the checkout of feature", () =>
			app.branches.headBranch() === "feature" ? true : null,
		);

		await app.branches.checkout("main");
		await waitFor("the checkout of main", () =>
			app.branches.headBranch() === "main" ? true : null,
		);

		app.dialog.confirms();
		await app.branches.contextMenu("feature");
		app.contextMenu.choose("Delete");

		await waitFor("the feature branch to go", () =>
			app.branches.lists("feature") ? null : true,
		);
		await waitFor("the feature pill to go", () =>
			app.repo.refPills().includes("feature") ? null : true,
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
			waitFor("the delete report", () => app.toasts().at(0) ?? null),
		).resolves.toMatch(/^Deleted branch feature \(was [0-9a-f]{7}\)$/);
		expect(app.dialog.shown).toEqual([
			"Delete branch 'feature' with the 1 commit no other branch or tag contains?",
		]);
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
			execFileSync("git", ["config", "--get", "branch.feature.merge"], {
				cwd: app.repo.path,
				encoding: "utf8",
			}).trim();
		await app.repo.open();
		app.dialog.confirms();
		await app.branches.contextMenu("feature");
		app.contextMenu.choose("Delete");
		await waitFor("the feature branch to go", () =>
			app.branches.lists("feature") ? null : true,
		);

		await app.toolbar.undo();

		await waitFor("the feature branch to come back", () =>
			app.branches.lists("feature") ? true : null,
		);
		expect(upstream()).toBe("refs/heads/feature");

		await app.toolbar.redo();

		await waitFor("the feature branch to go again", () =>
			app.branches.lists("feature") ? null : true,
		);
	});

	// An edit the new branch's tree does not touch rides along, as git switch -c does.
	it("creates a branch over an uncommitted edit and carries the edit onto it", async () => {
		const app = await setup({ repo: TWO_COMMITS });
		await app.repo.open();
		writeFileSync(join(app.repo.path, "c1.txt"), "edited");
		await app.events.externalChange(app.repo.path);
		app.elapse();

		await app.branches.create("feature");

		await waitFor("the checkout of feature", () =>
			app.branches.headBranch() === "feature" ? true : null,
		);
		await app.staging.open();
		await expect(
			waitFor("the edit in the unstaged list", () => {
				const files = app.staging.unstagedFiles();
				return files.length > 0 ? files : null;
			}),
		).resolves.toEqual(["M c1.txt"]);
		expect(readFileSync(join(app.repo.path, "c1.txt"), "utf8")).toBe("edited");
	});

	// The remote route reaches the registered command, not a stub of it.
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

		await waitFor("the checkout of topic", () =>
			app.branches.headBranch() === "topic" ? true : null,
		);
	});
});
