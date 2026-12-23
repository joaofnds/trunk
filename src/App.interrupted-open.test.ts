import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { HeldReply } from "./__tests__/helpers/next-replies.js";
import { StartupHarness } from "./__tests__/helpers/startup-harness.js";

describe("a repository whose tab goes while it opens", () => {
	let app: StartupHarness;
	let opening: HeldReply;

	beforeEach(async () => {
		app = StartupHarness.withThreeTabs();
		app.host.preferences.set("recent_repos", [
			{ path: "/replacement", name: "replacement" },
		]);
		opening = app.host.holdNextReply("open_repo");
		app.start();
		await opening.entered;
	});

	afterEach(() => {
		app.teardown();
	});

	it("closes once it has opened", async () => {
		await app.close("active");
		await app.settle();
		const closedBefore = app.paths("close_repo").length;

		opening.release(null);
		await app.historyShown();

		expect(app.paths("close_repo").slice(closedBefore)).toEqual(["/active"]);
	});

	it("gives way to the next tab that is still there", async () => {
		await app.close("first");
		await app.close("active");

		opening.release(null);
		await app.historyShown();
		await app.prepareNextRepository();

		expect(app.tabNames()).toEqual(["last"]);
		expect(app.paths("open_repo")).toEqual(["/active", "/last"]);
		expect(app.paths("get_commit_graph")).toEqual(["/last"]);
	});

	it("leaves the repository that replaced it on screen", async () => {
		await app.pickRecent("replacement");
		await app.historyShown();

		opening.release(null);
		await app.settle();

		expect(app.tabNames()).toEqual(["first", "replacement", "last"]);
		expect(app.activeTab()).toBe("replacement");
		expect(app.paths("get_commit_graph")).toEqual(["/replacement"]);
	});

	it("closes without closing the repository that replaced it", async () => {
		await app.pickRecent("replacement");
		await app.historyShown();
		const closedBefore = app.paths("close_repo").length;

		opening.release(null);
		await app.settle();

		expect(app.paths("close_repo").slice(closedBefore)).toEqual(["/active"]);
		expect(app.paths("close_repo")).not.toContain("/replacement");
	});
});
