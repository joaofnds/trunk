import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { seedBranchesAndTags } from "./__tests__/helpers/app/branches-and-tags.js";
import { StartupHarness } from "./__tests__/helpers/app/startup-harness.js";
import { messagesShown } from "./__tests__/helpers/shown-toasts.js";

let app: StartupHarness;

beforeEach(() => {
	app = new StartupHarness(
		[{ id: "tab-1", repoPath: "/repo", repoName: "repo" }],
		"tab-1",
	);
	seedBranchesAndTags(app.host);
});

async function openApp(): Promise<void> {
	app.start();
	await screen.findAllByText("on main");
}

async function openAppWhilePushing(): Promise<void> {
	await openApp();
	app.host.holdNextReply("git_push");
	await fireEvent.click(screen.getByRole("button", { name: "Push" }));
	await waitFor(() => expect(app.host.count("git_push")).toBe(1));
}

function sidebar() {
	return within(screen.getByTestId("branch-sidebar"));
}

async function sidebarRow(name: string): Promise<Element> {
	if (name === "fix") {
		await fireEvent.click(await sidebar().findByText("Remote (1)"));
	}
	if (name === "v1") {
		await fireEvent.click(await sidebar().findByText("Tags (1)"));
	}
	return sidebar().findByText(name);
}

async function graphPill(name: string): Promise<Element> {
	const buttons = await screen.findAllByRole("button", { name });
	const pills = buttons.filter(
		(button) => button.closest("foreignObject") !== null,
	);
	expect(pills).toHaveLength(1);
	return pills[0] as Element;
}

async function remoteEntriesOn(target: Element, labels: readonly string[]) {
	await fireEvent.contextMenu(target);
	await waitFor(() =>
		expect(app.host.contextMenu.items().map(({ label }) => label)).toEqual(
			expect.arrayContaining(Array.from(labels)),
		),
	);
	return app.host.contextMenu
		.items()
		.filter(({ label }) => labels.includes(label));
}

const MENUS = [
	["the checked-out branch", "main", ["Pull", "Push"]],
	["another branch", "feature", ["Push feature"]],
	["a remote branch", "fix", ["Delete"]],
	["a tag", "v1", ["Push v1 to origin", "Delete v1 from origin"]],
] as const;

describe("while a push runs", () => {
	it.each(MENUS)(
		"turns off what the sidebar menu of %s would do on a remote",
		async (_, row, labels) => {
			await openAppWhilePushing();

			const entries = await remoteEntriesOn(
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
		async (_, pill, labels) => {
			await openAppWhilePushing();

			const entries = await remoteEntriesOn(
				await graphPill(pill === "fix" ? "origin/fix" : pill),
				Array.from(labels),
			);

			expect(entries).toEqual(
				labels.map((label) => ({ label, enabled: false })),
			);
		},
	);
});

async function menuOn(target: Element): Promise<string[]> {
	await fireEvent.contextMenu(target);
	await waitFor(() => expect(app.host.contextMenu.items()).not.toEqual([]));
	return app.host.contextMenu.items().map(({ label }) => label);
}

const BRANCHES = [
	["the checked-out branch", "main"],
	["another branch", "feature"],
] as const;
const REMOTE_ENTRIES = ["Pull", "Push", "Push feature"];

describe("in a repository with no remotes", () => {
	beforeEach(() => app.host.seedResponse("list_remotes", []));

	it.each(BRANCHES)(
		"leaves the remote entries out of the sidebar menu of %s",
		async (_, name) => {
			await openApp();

			const labels = await menuOn(await sidebarRow(name));

			expect(labels.filter((label) => REMOTE_ENTRIES.includes(label))).toEqual(
				[],
			);
		},
	);

	it.each(BRANCHES)(
		"leaves the remote entries out of the graph menu of %s",
		async (_, name) => {
			await openApp();

			const labels = await menuOn(await graphPill(name));

			expect(labels.filter((label) => REMOTE_ENTRIES.includes(label))).toEqual(
				[],
			);
		},
	);
});

describe("when the remotes cannot be read", () => {
	it("says so as the branch menu opens", async () => {
		await openApp();
		app.host
			.holdNextReply("list_remotes")
			.reject({ code: "git_error", message: "bad config" });

		await menuOn(await sidebarRow("feature"));

		expect(messagesShown()).toEqual([
			"Could not read the remotes, so the menu leaves them out. bad config",
		]);
	});
});
