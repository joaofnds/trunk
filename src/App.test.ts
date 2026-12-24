import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import { clockContext } from "./__tests__/helpers/clock-context.js";
import { makeCommit } from "./__tests__/helpers/factories";
import { RepositoryReadHost } from "./__tests__/helpers/repository-read-host.js";
import App from "./App.svelte";
import type { GraphCommit } from "./lib/command-replies.js";

if (typeof Element.prototype.scrollTo === "undefined") {
	Element.prototype.scrollTo = () => {};
}

if (typeof Element.prototype.scrollIntoView === "undefined") {
	Element.prototype.scrollIntoView = () => {};
}

const REPO_A = "/repo/A";
const REPO_B = "/repo/B";

let host: RepositoryReadHost;

function graphPathsRequested(): unknown[] {
	return host.sent("get_commit_graph").map(({ path }) => path);
}

function showHistory(commits: readonly GraphCommit[]) {
	host.seedGraph({
		commits,
		max_columns: 1,
		has_more: false,
		checked: true,
		revision: 1,
	});
}

// jsdom inherits custom properties but never substitutes var(), so the header
// cell's width is resolved here the way the engine would resolve it.
function refHeaderWidth(container: HTMLElement): string | undefined {
	const cell = container.querySelector<HTMLElement>(
		"[data-testid=column-header] > [data-column=ref]",
	);
	if (!cell) return undefined;
	const width = getComputedStyle(cell).width;
	const reference = /^var\((--[\w-]+)\)$/.exec(width);
	if (!reference) return width;
	return getComputedStyle(cell).getPropertyValue(reference[1]).trim();
}

describe("App", () => {
	beforeEach(() => {
		host = RepositoryReadHost.untilTestEnds();
		host.preferences.set("open_tabs", [
			{ id: "tab-1", repoPath: REPO_A, repoName: "A" },
		]);
		host.preferences.set("active_tab_id", "tab-1");
		host.preferences.set("recent_repos", [
			{ name: "A", path: REPO_A },
			{ name: "B", path: REPO_B },
		]);
		host.seedResponse("get_push_target", { remote: "origin", branch: "main" });
		showHistory([
			makeCommit({
				oid: "a-head",
				parent_oids: ["a-parent"],
				is_head: true,
				in_head_chain: true,
			}),
		]);
	});

	describe("pane shortcuts", () => {
		const history = [
			makeCommit({ oid: "oid-3", summary: "third commit" }),
			makeCommit({ oid: "oid-2", summary: "second commit" }),
			makeCommit({ oid: "oid-1", summary: "first commit" }),
		];

		function detailOf(oid: string) {
			return {
				oid,
				short_oid: oid.slice(0, 7),
				summary: `commit ${oid}`,
				body: null,
				author_name: "Test",
				author_email: "test@test.com",
				author_timestamp: 0,
				committer_name: "Test",
				committer_email: "test@test.com",
				committer_timestamp: 0,
				parent_oids: [],
			};
		}

		function commitDetailsRequested(): unknown[] {
			return host.sent("get_commit_detail").map(({ oid }) => oid);
		}

		function rightPaneOf(container: HTMLElement): HTMLElement {
			const panes = container.querySelectorAll<HTMLElement>(
				'main > div > div[style*="width"]',
			);
			return panes[panes.length - 1];
		}

		beforeEach(() => {
			showHistory(history);
			host.answers("get_commit_detail", ({ oid }) => detailOf(String(oid)));
			host.seedResponse("list_commit_files", []);
			host.seedResponse("commit_stat", {
				files_changed: 0,
				insertions: 0,
				deletions: 0,
			});
		});

		it("collapses the right pane on Cmd+K and leaves a mid-history selection where it is", async () => {
			const { container, findAllByTestId } = render(App, {
				context: clockContext(),
			});
			const rows = await findAllByTestId("commit-row");
			await fireEvent.click(rows[1]);
			await waitFor(() => expect(commitDetailsRequested()).toEqual(["oid-2"]));

			window.dispatchEvent(
				new KeyboardEvent("keydown", { key: "k", metaKey: true }),
			);
			await waitFor(() =>
				expect(rightPaneOf(container).style.width).toBe("0px"),
			);

			expect(commitDetailsRequested()).toEqual(["oid-2"]);
		});

		it.each(["j", "k"])(
			"leaves Ctrl+%s to a focused text field on macOS",
			async (key) => {
				const platform = vi
					.spyOn(navigator, "platform", "get")
					.mockReturnValue("MacIntel");
				onTestFinished(() => platform.mockRestore());
				const { container, findAllByTestId } = render(App, {
					context: clockContext(),
				});
				await findAllByTestId("commit-row");
				const field = document.createElement("textarea");
				container.append(field);
				field.focus();

				const typed = field.dispatchEvent(
					new KeyboardEvent("keydown", {
						key,
						ctrlKey: true,
						bubbles: true,
						cancelable: true,
					}),
				);

				expect(typed).toBe(true);
			},
		);

		it.each([
			["Cmd+K in a text field on macOS", "MacIntel", { metaKey: true }],
			["Ctrl+K in a text field off macOS", "Win32", { ctrlKey: true }],
		])("collapses the right pane on %s", async (_, os, modifier) => {
			const platform = vi
				.spyOn(navigator, "platform", "get")
				.mockReturnValue(os);
			onTestFinished(() => platform.mockRestore());
			const { container, findAllByTestId } = render(App, {
				context: clockContext(),
			});
			await findAllByTestId("commit-row");
			const field = document.createElement("textarea");
			container.append(field);
			field.focus();

			field.dispatchEvent(
				new KeyboardEvent("keydown", { key: "k", bubbles: true, ...modifier }),
			);

			await waitFor(() =>
				expect(rightPaneOf(container).style.width).toBe("0px"),
			);
		});

		it("collapses the right pane on Ctrl+K with no text field focused on macOS", async () => {
			const platform = vi
				.spyOn(navigator, "platform", "get")
				.mockReturnValue("MacIntel");
			onTestFinished(() => platform.mockRestore());
			const { container, findAllByTestId } = render(App, {
				context: clockContext(),
			});
			await findAllByTestId("commit-row");

			window.dispatchEvent(
				new KeyboardEvent("keydown", { key: "k", ctrlKey: true }),
			);

			await waitFor(() =>
				expect(rightPaneOf(container).style.width).toBe("0px"),
			);
		});

		it("collapses the left pane on Cmd+J and leaves a mid-history selection where it is", async () => {
			const { container, findAllByTestId } = render(App, {
				context: clockContext(),
			});
			const rows = await findAllByTestId("commit-row");
			await fireEvent.click(rows[1]);
			await waitFor(() => expect(commitDetailsRequested()).toEqual(["oid-2"]));

			window.dispatchEvent(
				new KeyboardEvent("keydown", { key: "j", metaKey: true }),
			);
			await waitFor(() =>
				expect(
					container.querySelector<HTMLElement>(
						'main > div > div[style*="width"]',
					)?.style.width,
				).toBe("0px"),
			);

			expect(commitDetailsRequested()).toEqual(["oid-2"]);
		});
	});

	it("gives a recent repository the column widths stored for every repository before they were per repository at launch, before any repository is open", async () => {
		host.preferences.set("open_tabs", [
			{ id: "tab-1", repoPath: null, repoName: "" },
		]);
		host.preferences.set("column_widths", { ref: 200 });
		host.preferences.set("resized_columns", ["ref"]);

		render(App, { context: clockContext() });

		await waitFor(() =>
			expect(host.preferences.get(`column_user_widths:${REPO_B}`)).toEqual({
				ref: 200,
			}),
		);
	});

	it("opens a repository at the column widths stored for every repository before they were per repository", async () => {
		host.preferences.set("column_widths", { ref: 200 });
		host.preferences.set("resized_columns", ["ref"]);

		const { container } = render(App, { context: clockContext() });

		await waitFor(() => expect(refHeaderWidth(container)).toBe("200px"));
	});

	it("hands the arrow keys to the commit list of the tab Ctrl+Tab shows", async () => {
		host.preferences.set("open_tabs", [
			{ id: "tab-1", repoPath: REPO_A, repoName: "A" },
			{ id: "tab-2", repoPath: REPO_B, repoName: "B" },
		]);
		const { container } = render(App, { context: clockContext() });
		const shownCommitList = () =>
			Array.from(
				container.querySelectorAll<HTMLElement>(
					'[role="listbox"][aria-multiselectable="true"]',
				),
			).find((list) => !list.closest(".invisible"));
		await waitFor(() => expect(shownCommitList()).toBeDefined());
		const left = shownCommitList();
		left?.focus();

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "Tab", ctrlKey: true }),
		);

		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_B));
		await waitFor(() => {
			const shown = shownCommitList();
			expect(shown).not.toBe(left);
			expect(document.activeElement).toBe(shown);
		});
	});

	it("loads the new repository's graph when a tab swaps repositories in place", async () => {
		const { getByText } = render(App, { context: clockContext() });
		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_A));

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);
		const entry = await waitFor(() => getByText("B"));
		entry.click();

		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_B));
	});

	it("drops a pending redo when a tab swaps repositories in place", async () => {
		host.seedResponse("check_undo_available", true);
		host.seedResponse("head_oid", "a-head");
		host.seedResponse("undo_commit", {
			head_oid: "a-parent",
			undone_oid: "a-head",
		});
		const { getByLabelText, getByText } = render(App, {
			context: clockContext(),
		});
		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_A));

		const undo = await waitFor(() => getByLabelText("Undo"));
		await waitFor(() => expect(undo).not.toBeDisabled());
		undo.click();
		await waitFor(() => expect(getByLabelText("Redo")).not.toBeDisabled());

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);
		const entry = await waitFor(() => getByText("B"));
		entry.click();

		await waitFor(() => expect(getByLabelText("Redo")).toBeDisabled());
	});

	// The pull never settles here, which is the point: its in-flight flag belongs
	// to the outgoing repository. Carried across, it disables the incoming
	// repository's Pull and Push with nothing left to turn them back on.
	it("leaves the incoming repository's remote controls usable after swapping mid-pull", async () => {
		host.holdNextReply("git_pull");

		const { getByLabelText, getByText } = render(App, {
			context: clockContext(),
		});
		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_A));

		const pull = await waitFor(() => getByLabelText("Pull"));
		await waitFor(() => expect(pull).not.toBeDisabled());
		pull.click();
		await waitFor(() =>
			expect(getByLabelText("Pull")).toHaveAttribute("aria-busy", "true"),
		);

		window.dispatchEvent(
			new KeyboardEvent("keydown", { key: "r", metaKey: true }),
		);
		const entry = await waitFor(() => getByText("B"));
		entry.click();

		await waitFor(() => expect(graphPathsRequested()).toContain(REPO_B));
		await waitFor(() =>
			expect(getByLabelText("Pull")).not.toHaveAttribute("aria-busy"),
		);
		expect(getByLabelText("Pull")).not.toBeDisabled();
		expect(getByLabelText("Push")).not.toBeDisabled();
	});
});
