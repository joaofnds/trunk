import { beforeEach, describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import type { HeldReply } from "./__tests__/helpers/next-replies.js";
import { repliesShown } from "./__tests__/helpers/replies-shown.js";
import App from "./App.svelte";

describe(App, () => {
	describe("a repository whose tab goes while it opens", () => {
		let app: StartupHarness;
		let opening: HeldReply<"open_repo">;

		beforeEach(async () => {
			app = StartupHarness.withThreeTabs();
			app.host.preferences.set("recent_repos", [
				{ path: "/replacement", name: "replacement" },
			]);
			opening = app.host.holdNextReply("open_repo");
			app.start();
			await opening.entered;
		});

		it("closes once it has opened", async () => {
			await app.close("active");
			await repliesShown();
			const closedBefore = app.paths("close_repo").length;

			opening.release();
			await app.historyShown();

			expect(app.paths("close_repo").slice(closedBefore)).toEqual(["/active"]);
		});

		it("gives way to the next tab that is still there", async () => {
			await app.close("first");
			await app.close("active");

			opening.release();
			await app.historyShown();
			await app.prepareNextRepository();

			expect(app.tabNames()).toEqual(["last"]);
			expect(app.paths("open_repo")).toEqual(["/active", "/last"]);
			expect(app.paths("get_commit_graph")).toEqual(["/last"]);
		});

		it("leaves the repository that replaced it on screen", async () => {
			await app.pickRecent("replacement");
			await app.historyShown();

			opening.release();
			await repliesShown();

			expect(app.tabNames()).toEqual(["first", "replacement", "last"]);
			expect(app.activeTab()).toBe("replacement");
			expect(app.paths("get_commit_graph")).toEqual(["/replacement"]);
		});

		it("closes without closing the repository that replaced it", async () => {
			await app.pickRecent("replacement");
			await app.historyShown();
			const closedBefore = app.paths("close_repo").length;

			opening.release();
			await repliesShown();

			expect(app.paths("close_repo").slice(closedBefore)).toEqual(["/active"]);
			expect(app.paths("close_repo")).not.toContain("/replacement");
		});
	});
});
