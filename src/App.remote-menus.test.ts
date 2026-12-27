import { beforeEach, describe, expect, it } from "vitest";
import { seedBranchesAndTags } from "./__tests__/helpers/app/branches-and-tags.js";
import {
	graphPill,
	menuLabelsOn,
	openAppWhilePushing,
	openOnMain,
	remoteEntriesOn,
	sidebarRow,
} from "./__tests__/helpers/app/remote-menus.js";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { messagesShown } from "./__tests__/helpers/shown-toasts.js";
import App from "./App.svelte";

const BRANCHES = [
	["the checked-out branch", "main"],
	["another branch", "feature"],
] as const;
const REMOTE_ENTRIES = ["Pull", "Push", "Push feature"];

let app: StartupHarness;

beforeEach(() => {
	app = new StartupHarness(
		[{ id: "tab-1", repoPath: "/repo", repoName: "repo" }],
		"tab-1",
	);
	seedBranchesAndTags(app.host);
});

const MENUS = [
	["the checked-out branch", "main", "main", ["Pull", "Push"]],
	["another branch", "feature", "feature", ["Push feature"]],
	["a remote branch", "fix", "origin/fix", ["Delete"]],
	["a tag", "v1", "v1", ["Push v1 to origin", "Delete v1 from origin"]],
] as const;

describe(App, () => {
	describe("while a push runs", () => {
		it.each(MENUS)(
			"turns off what the sidebar menu of %s would do on a remote",
			async (_, row, _pill, labels) => {
				await openAppWhilePushing(app);

				const entries = await remoteEntriesOn(
					app,
					await sidebarRow(row),
					Array.from(labels),
				);

				expect(entries).toEqual(
					labels.map((label) => ({ label, enabled: false })),
				);
			},
		);

		it.each(MENUS)(
			"turns off what the graph menu of %s would do on a remote",
			async (_, _row, pill, labels) => {
				await openAppWhilePushing(app);

				const entries = await remoteEntriesOn(
					app,
					await graphPill(pill),
					Array.from(labels),
				);

				expect(entries).toEqual(
					labels.map((label) => ({ label, enabled: false })),
				);
			},
		);
	});

	describe("in a repository with no remotes", () => {
		beforeEach(() => app.host.seedResponse("list_remotes", []));

		it.each(BRANCHES)(
			"leaves the remote entries out of the sidebar menu of %s",
			async (_, name) => {
				await openOnMain(app);

				const labels = await menuLabelsOn(app, await sidebarRow(name));

				expect(
					labels.filter((label) => REMOTE_ENTRIES.includes(label)),
				).toEqual([]);
			},
		);

		it.each(BRANCHES)(
			"leaves the remote entries out of the graph menu of %s",
			async (_, name) => {
				await openOnMain(app);

				const labels = await menuLabelsOn(app, await graphPill(name));

				expect(
					labels.filter((label) => REMOTE_ENTRIES.includes(label)),
				).toEqual([]);
			},
		);
	});

	describe("when the remotes cannot be read", () => {
		it("says so as the branch menu opens", async () => {
			await openOnMain(app);
			app.host
				.holdNextReply("list_remotes")
				.reject({ code: "git_error", message: "bad config" });

			await menuLabelsOn(app, await sidebarRow("feature"));

			expect(messagesShown()).toEqual([
				"Could not read the remotes, so the menu leaves them out. bad config",
			]);
		});
	});
});
