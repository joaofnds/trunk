import { screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import {
	pushThenCloseTab,
	reopenRepository,
	startThenCloseTab,
} from "./__tests__/helpers/app/closed-while-running.js";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { aPull } from "./__tests__/helpers/pulled.js";
import { messagesShown } from "./__tests__/helpers/shown-toasts.js";
import App from "./App.svelte";
import { toasts } from "./lib/toast.svelte.js";

let app: StartupHarness;

beforeEach(async () => {
	app = new StartupHarness(
		[{ id: "tab-1", repoPath: "/repo", repoName: "repo" }],
		"tab-1",
	);
	app.host.preferences.set("recent_repos", [{ path: "/repo", name: "repo" }]);
	await app.launch();
});

describe(App, () => {
	describe("a push whose tab closes before it ends", () => {
		it("reports its failure, since no tab shows it", async () => {
			const push = await pushThenCloseTab(app);

			push.reject({ code: "remote_error", message: "pre-push hook refused" });

			await waitFor(() =>
				expect(messagesShown()).toEqual([
					"Could not finish the push from repo after its tab closed: pre-push hook refused",
				]),
			);
		});

		it("shows as running in a tab that opens its repository again", async () => {
			await pushThenCloseTab(app);

			await reopenRepository(app);

			expect(screen.getByRole("button", { name: "Push" })).toHaveAttribute(
				"aria-busy",
				"true",
			);
		});

		it("reports its failure in the tab that opened its repository again", async () => {
			const push = await pushThenCloseTab(app);
			await reopenRepository(app);

			push.reject({ code: "remote_error", message: "pre-push hook refused" });

			await screen.findByText("Could not push: pre-push hook refused");
			expect(toasts.items).toEqual([]);
		});

		it("leaves a failure it already reported out of a tab opened after it", async () => {
			const push = await pushThenCloseTab(app);
			push.reject({ code: "remote_error", message: "pre-push hook refused" });
			await waitFor(() => expect(toasts.items).toHaveLength(1));

			await reopenRepository(app);

			expect(
				screen.queryByText("Could not push: pre-push hook refused"),
			).toBeNull();
			expect(screen.getByRole("button", { name: "Push" })).not.toHaveAttribute(
				"aria-busy",
				"true",
			);
		});
	});

	describe("a pull whose tab closes before it lands", () => {
		it("names its repository when it lands, since no tab shows it", async () => {
			const pull = await startThenCloseTab(app, "git_pull", "Pull");

			pull.release(aPull());

			await waitFor(() =>
				expect(messagesShown()).toEqual([
					"The pull from repo finished after its tab closed.",
				]),
			);
		});
	});
});
