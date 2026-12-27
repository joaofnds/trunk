import { fireEvent, screen } from "@testing-library/svelte";
import { describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { UpdatingApp } from "./__tests__/helpers/app/updating-app.js";
import { makeBranch, makeCommit } from "./__tests__/helpers/factories.js";
import { graphOf } from "./__tests__/helpers/graph-commits.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";
import type { RefsResponse } from "./lib/command-replies.js";

const first = { id: "first", repoPath: "/first", repoName: "first" };
const second = { id: "second", repoPath: "/second", repoName: "second" };
const hiddenTopic = { hiddenRefs: ["refs/heads/topic"], hiddenStashes: [] };
const topicRefs: RefsResponse = {
	detached_head: null,
	local: [makeBranch("topic")],
	remote: [],
	tags: [],
	stashes: [],
};
const filteredGraph = graphOf(
	[makeCommit({ oid: "history", summary: "filtered history" })],
	{ revision: 2 },
);

let app: StartupHarness;
describe(App, () => {
	describe("ref visibility", () => {
		it("restores just the selected tab when saved tabs share a repository path", async () => {
			app = new StartupHarness(
				[first, { ...second, repoPath: first.repoPath }],
				second.id,
			);

			app.start();
			await screen.findByText("restored history");
			await app.prepareNextRepository();

			expect(screen.queryByRole("tab", { name: first.repoName })).toBeNull();
			expect(
				screen.getByRole("tab", { name: second.repoName }),
			).toHaveAttribute("aria-selected", "true");
			expect(app.paths("open_repo")).toEqual([first.repoPath]);
		});

		it("loads another repository's first graph while a visibility save is held", async () => {
			app = new StartupHarness([first, second], first.id);
			app.host.seedResponse("list_refs", topicRefs);
			app.host.seedResponse("set_ref_visibility", filteredGraph);
			await app.launch();
			const save = app.host.holdNextReply(
				"prefs_set",
				({ key }) => key === "ref_visibility",
			);
			await fireEvent.click(await screen.findByLabelText("Hide topic"));
			await save.entered;

			await app.activate(second.repoName);
			await repliesShown();

			expect(app.paths("get_commit_graph")).toEqual([
				first.repoPath,
				second.repoPath,
			]);
		});
	});

	describe("restart while a ref's visibility is being saved", () => {
		it("waits for the save", async () => {
			const app = UpdatingApp.withOneRepository();
			app.hasDownloaded();
			app.host.seedResponse("list_refs", topicRefs);
			app.host.seedResponse("set_ref_visibility", filteredGraph);
			await app.launch();
			const save = app.host.holdNextReply(
				"prefs_set",
				({ key }) => key === "ref_visibility",
			);
			await fireEvent.click(await screen.findByLabelText("Hide topic"));

			await app.confirmRestart();
			await save.entered;
			app.clock.advanceBy(0);
			await repliesShown();

			expect(app.frozen()).toBe(false);
			expect(app.host.count("updates_prepare")).toBe(0);
		});

		it("saves the visibility again under the restart's permit", async () => {
			const app = UpdatingApp.withOneRepository();
			app.hasDownloaded("restart-permit");
			app.host.seedResponse("list_refs", topicRefs);
			app.host.seedResponse("set_ref_visibility", filteredGraph);
			await app.launch();
			await fireEvent.click(await screen.findByLabelText("Hide topic"));

			await app.confirmRestart();
			await app.untilRestartBegins();
			await repliesShown();

			expect(app.host.sent("prefs_set")).toContainEqual({
				key: "ref_visibility",
				value: { "/active": hiddenTopic },
				__updatePermit: "restart-permit",
			});
			expect(app.host.count("updates_install")).toBe(1);
		});
	});
});
