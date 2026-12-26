import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { aPull } from "./__tests__/helpers/pulled.js";
import { messagesShown } from "./__tests__/helpers/shown-toasts.js";
import type { CommandName } from "./lib/invoke.js";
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

async function startThenCloseTab(command: CommandName, button: string) {
	const operation = app.host.holdNextReply(command);
	await fireEvent.click(screen.getByRole("button", { name: button }));
	await operation.entered;
	await app.close("repo");
	await waitFor(() => expect(app.host.count("close_repo")).toBe(1));
	return operation;
}

function pushThenCloseTab() {
	return startThenCloseTab("git_push", "Push");
}

async function reopenRepository(): Promise<void> {
	await app.pickRecent("repo");
	await app.historyShown();
}

describe("a push whose tab closes before it ends", () => {
	it("reports its failure, since no tab shows it", async () => {
		const push = await pushThenCloseTab();

		push.reject({ code: "remote_error", message: "pre-push hook refused" });

		await waitFor(() =>
			expect(messagesShown()).toEqual([
				"The push from repo failed after its tab closed. pre-push hook refused",
			]),
		);
	});

	it("shows as running in a tab that opens its repository again", async () => {
		await pushThenCloseTab();

		await reopenRepository();

		expect(screen.getByRole("button", { name: "Push" })).toHaveAttribute(
			"aria-busy",
			"true",
		);
	});

	it("reports its failure in the tab that opened its repository again", async () => {
		const push = await pushThenCloseTab();
		await reopenRepository();

		push.reject({ code: "remote_error", message: "pre-push hook refused" });

		await screen.findByText("pre-push hook refused");
		expect(toasts.items).toEqual([]);
	});

	it("leaves a failure it already reported out of a tab opened after it", async () => {
		const push = await pushThenCloseTab();
		push.reject({ code: "remote_error", message: "pre-push hook refused" });
		await waitFor(() => expect(toasts.items).toHaveLength(1));

		await reopenRepository();

		expect(screen.queryByText("pre-push hook refused")).toBeNull();
		expect(screen.getByRole("button", { name: "Push" })).not.toHaveAttribute(
			"aria-busy",
			"true",
		);
	});
});

describe("a pull whose tab closes before it lands", () => {
	it("names its repository when it lands, since no tab shows it", async () => {
		const pull = await startThenCloseTab("git_pull", "Pull");

		pull.release(aPull());

		await waitFor(() =>
			expect(messagesShown()).toEqual([
				"The pull from repo finished after its tab closed.",
			]),
		);
	});
});
