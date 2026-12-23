import { fireEvent, screen, waitFor } from "@testing-library/svelte";
import { type ComponentProps, flushSync } from "svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type DiffPanel from "../__tests__/helpers/controlled-diff-panel.svelte";
import { pressLine } from "../__tests__/helpers/diff-lines.js";
import { diffPanelHost } from "../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../__tests__/helpers/repository-read-host.js";
import { flushPrefs, showDiff } from "../__tests__/helpers/shown-diff.js";
import { toastsShown } from "../__tests__/helpers/shown-toasts.js";
import { stagingCompletion } from "../__tests__/helpers/staging-completion.js";
import type { FileDiff } from "../lib/command-replies.js";
import type { CommandName } from "../lib/invoke.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe("DiffPanel hunk actions", () => {
	/** Until the diff is read again, a second press would act from hunks the
	 *  first one changed. */
	describe("while the diff is read again after one", () => {
		const twoHunkDiff: FileDiff = {
			path: "src/main.ts",
			old_path: null,
			status: "Modified",
			is_binary: false,
			old_size: null,
			new_size: null,
			old_id: null,
			new_id: null,
			hunks: [
				{
					header: "@@ -1,1 +1,1 @@",
					old_start: 1,
					fingerprint: "first",
					old_lines: 1,
					new_start: 1,
					new_lines: 1,
					lines: [
						{
							origin: "Add",
							content: "first hunk",
							old_lineno: null,
							new_lineno: 1,
							spans: [],
							pairing: { kind: "unknown" },
						},
					],
				},
				{
					header: "@@ -20,1 +20,1 @@",
					old_start: 20,
					fingerprint: "second",
					old_lines: 1,
					new_start: 20,
					new_lines: 1,
					lines: [
						{
							origin: "Add",
							content: "second hunk",
							old_lineno: null,
							new_lineno: 20,
							spans: [],
							pairing: { kind: "unknown" },
						},
					],
				},
			],
		};

		function stageHunkCalls() {
			return host.sent("stage_hunk").length;
		}

		it("stages one hunk at a time", async () => {
			let releaseRefetch: () => void = () => {};
			const reload = vi.fn(
				() =>
					new Promise<void>((resolve) => {
						releaseRefetch = resolve;
					}),
			);
			await showDiff({
				fileDiffs: [twoHunkDiff],
				diffKind: "unstaged",
				repoPath: "/test/repo",
				selectedPath: "src/main.ts",
				onstagingaction: () => stagingCompletion(reload),
			});

			await fireEvent.click(
				screen.getAllByRole("button", { name: "Stage Hunk" })[0],
			);
			await flushPrefs();
			expect(stageHunkCalls()).toBe(1);
			expect(reload).toHaveBeenCalledOnce();

			await fireEvent.click(
				screen.getAllByRole("button", { name: "Stage Hunk" })[1],
			);
			await flushPrefs();
			expect(stageHunkCalls()).toBe(1);

			releaseRefetch();
			await flushPrefs();

			await fireEvent.click(
				screen.getAllByRole("button", { name: "Stage Hunk" })[1],
			);
			await flushPrefs();
			expect(stageHunkCalls()).toBe(2);
		});

		it.each([
			{ diffKind: "unstaged", label: "Discard Hunk", cmd: "discard_hunk" },
			{ diffKind: "staged", label: "Unstage Hunk", cmd: "unstage_hunk" },
		] as const)(
			"sends the hunk $label was pressed on, and no other",
			async ({ diffKind, label, cmd }) => {
				host.dialog.confirms();
				let releaseRefetch: () => void = () => {};
				const reload = vi.fn(
					() =>
						new Promise<void>((resolve) => {
							releaseRefetch = resolve;
						}),
				);
				await showDiff({
					fileDiffs: [twoHunkDiff],
					diffKind,
					repoPath: "/test/repo",
					selectedPath: "src/main.ts",
					onstagingaction: () => stagingCompletion(reload),
				});
				const calls = () => host.sent(cmd);

				await fireEvent.click(
					screen.getAllByRole("button", { name: label })[1],
				);
				await waitFor(() => expect(calls()).toHaveLength(1));
				expect(calls()).toEqual([
					expect.objectContaining({
						path: "/test/repo",
						filePath: "src/main.ts",
						hunk: {
							old_start: 20,
							fingerprint: "second",
						},
					}),
				]);

				await fireEvent.click(
					screen.getAllByRole("button", { name: label })[0],
				);
				await vi.dynamicImportSettled();
				await flushPrefs();
				expect(calls()).toHaveLength(1);

				releaseRefetch();
				await flushPrefs();
			},
		);
	});

	const rewrite = {
		header: "@@ -20,1 +20,1 @@",
		old_start: 20,
		fingerprint: "rewrite",
		old_lines: 1,
		new_start: 20,
		new_lines: 1,
		lines: [
			{
				origin: "Delete" as const,
				content: "old twenty",
				old_lineno: 20,
				new_lineno: null,
				spans: [],
				pairing: { kind: "unknown" as const },
			},
			{
				origin: "Add" as const,
				content: "new twenty",
				old_lineno: null,
				new_lineno: 20,
				spans: [],
				pairing: { kind: "unknown" as const },
			},
		],
	};

	const shownDiff: FileDiff = {
		path: "src/main.ts",
		old_path: null,
		status: "Modified",
		is_binary: false,
		old_size: null,
		new_size: null,
		old_id: null,
		new_id: null,
		hunks: [rewrite],
	};

	// An editor inserted a line at the top while the confirmation was open, so
	// the hunk the user saw is now the second one, a line further down.
	const reloadedDiff: FileDiff = {
		...shownDiff,
		hunks: [
			{
				header: "@@ -0,0 +1,1 @@",
				old_start: 0,
				old_lines: 0,
				new_start: 1,
				new_lines: 1,
				lines: [
					{
						origin: "Add",
						content: "new one",
						old_lineno: null,
						new_lineno: 1,
						spans: [],
						pairing: { kind: "unknown" },
					},
				],
			},
			{
				...rewrite,
				header: "@@ -20,1 +21,1 @@",
				new_start: 21,
				lines: [rewrite.lines[0], { ...rewrite.lines[1], new_lineno: 21 }],
			},
		],
	};

	const shownHunk = {
		old_start: 20,
		fingerprint: "rewrite",
	};

	function sent(command: CommandName) {
		return host.sent(command)[0];
	}

	function renderShown({
		diffKind = "unstaged",
		onstagingaction,
	}: Pick<
		ComponentProps<typeof DiffPanel>,
		"diffKind" | "onstagingaction"
	> = {}) {
		return showDiff({
			fileDiffs: [shownDiff],
			diffKind,
			repoPath: "/test/repo",
			selectedPath: "src/main.ts",
			onstagingaction,
		});
	}

	it("discards the hunk it showed when the diff reloads during the confirmation", async () => {
		host.dialog.confirms();
		const view = await renderShown();
		host.dialog.whileAsking(() => {
			void view.rerender({ fileDiffs: [reloadedDiff] });
			flushSync();
		});

		await fireEvent.click(screen.getByRole("button", { name: "Discard Hunk" }));

		await waitFor(() =>
			expect(sent("discard_hunk")).toMatchObject({ hunk: shownHunk }),
		);
	});

	it("discards the lines it counted when the diff reloads during the confirmation", async () => {
		host.dialog.confirms();
		host.seedResponse("discard_lines", { file_still_changed: false });
		const discarded = vi.fn(async () => {});
		const onstagingaction = vi.fn(() => stagingCompletion(discarded));
		const view = await renderShown({ onstagingaction });
		await pressLine("new twenty");
		host.dialog.whileAsking(() => {
			void view.rerender({
				diffKind: "staged",
				fileDiffs: [reloadedDiff],
			});
			flushSync();
		});

		await fireEvent.click(
			screen.getByRole("button", { name: "Discard Lines (1)" }),
		);

		await waitFor(() => expect(discarded).toHaveBeenCalledWith("discard"));
		expect(onstagingaction).toHaveBeenCalledExactlyOnceWith(
			"src/main.ts",
			"unstaged",
		);
		expect(sent("discard_lines")).toMatchObject({
			hunk: shownHunk,
			lineIndices: [1],
		});
	});

	describe("after an action on the only hunk shown", () => {
		beforeEach(() => host.dialog.confirms());

		function reply(command: CommandName, fileStillChanged: boolean) {
			host.seedResponse(command, { file_still_changed: fileStillChanged });
		}

		async function pressHunkAction(name: string) {
			await fireEvent.click(screen.getByRole("button", { name }));
		}

		async function pressLinesAction(name: string) {
			await pressLine("new twenty");
			await fireEvent.click(screen.getByRole("button", { name }));
		}

		const actions = [
			{
				action: "Stage Hunk",
				press: pressHunkAction,
				command: "stage_hunk",
				diffKind: "unstaged",
				emptied: "stage",
			},
			{
				action: "Unstage Hunk",
				press: pressHunkAction,
				command: "unstage_hunk",
				diffKind: "staged",
				emptied: "unstage",
			},
			{
				action: "Discard Hunk",
				press: pressHunkAction,
				command: "discard_hunk",
				diffKind: "unstaged",
				emptied: "discard",
			},
			{
				action: "Stage Lines (1)",
				press: pressLinesAction,
				command: "stage_lines",
				diffKind: "unstaged",
				emptied: "stage",
			},
			{
				action: "Unstage Lines (1)",
				press: pressLinesAction,
				command: "unstage_lines",
				diffKind: "staged",
				emptied: "unstage",
			},
			{
				action: "Discard Lines (1)",
				press: pressLinesAction,
				command: "discard_lines",
				diffKind: "unstaged",
				emptied: "discard",
			},
		] as const;

		it.each(actions)(
			"stays on a file $action leaves a change in",
			async ({ action, press, command, diffKind }) => {
				reply(command, true);
				const completed = vi.fn(async () => {});
				const onstagingaction = vi.fn(() => stagingCompletion(completed));
				await renderShown({ diffKind, onstagingaction });

				await press(action);

				await waitFor(() => expect(completed).toHaveBeenCalledWith(undefined));
				expect(onstagingaction).toHaveBeenCalledWith("src/main.ts", diffKind);
			},
		);

		it.each(actions)(
			"moves on from a file $action leaves no change in",
			async ({ action, press, command, diffKind, emptied }) => {
				reply(command, false);
				const completed = vi.fn(async () => {});
				const onstagingaction = vi.fn(() => stagingCompletion(completed));
				await renderShown({ diffKind, onstagingaction });

				await press(action);

				await waitFor(() => expect(completed).toHaveBeenCalledWith(emptied));
				expect(onstagingaction).toHaveBeenCalledWith("src/main.ts", diffKind);
			},
		);
	});

	describe("when the file changed since its diff was shown", () => {
		const staleToast =
			"src/main.ts changed since its diff was shown, so nothing was done. The diff now shows the file as it is.";

		beforeEach(() => host.dialog.confirms());

		function refuseAsStale(command: CommandName) {
			host.refuses(command, { code: "stale_hunk", message: "stale" });
		}

		function awaitReload() {
			let reloaded: (filePath: string) => void = () => {};
			const reload = new Promise<string>((resolve) => {
				reloaded = resolve;
			});
			return {
				reload,
				onstagingaction: (filePath: string) =>
					stagingCompletion(async () => reloaded(filePath)),
			};
		}

		it.each([
			{ action: "Stage Hunk", command: "stage_hunk", diffKind: "unstaged" },
			{ action: "Unstage Hunk", command: "unstage_hunk", diffKind: "staged" },
			{ action: "Discard Hunk", command: "discard_hunk", diffKind: "unstaged" },
		] as const)(
			"reloads the diff and says nothing was done after $action",
			async ({ action, command, diffKind }) => {
				refuseAsStale(command);
				const reloads = awaitReload();
				await renderShown({
					diffKind,
					onstagingaction: reloads.onstagingaction,
				});

				await fireEvent.click(screen.getByRole("button", { name: action }));

				expect(await reloads.reload).toBe("src/main.ts");
				expect(toastsShown()).toEqual([{ message: staleToast, kind: "error" }]);
			},
		);

		it.each([
			{
				action: "Stage Lines (1)",
				command: "stage_lines",
				diffKind: "unstaged",
			},
			{
				action: "Unstage Lines (1)",
				command: "unstage_lines",
				diffKind: "staged",
			},
			{
				action: "Discard Lines (1)",
				command: "discard_lines",
				diffKind: "unstaged",
			},
		] as const)(
			"reloads the diff and says nothing was done after $action",
			async ({ action, command, diffKind }) => {
				refuseAsStale(command);
				const reloads = awaitReload();
				await renderShown({
					diffKind,
					onstagingaction: reloads.onstagingaction,
				});
				await pressLine("new twenty");

				await fireEvent.click(screen.getByRole("button", { name: action }));

				expect(await reloads.reload).toBe("src/main.ts");
				expect(toastsShown()).toEqual([{ message: staleToast, kind: "error" }]);
				expect(screen.queryByRole("button", { name: action })).toBeNull();
			},
		);
	});

	describe("when a line action lands", () => {
		beforeEach(() => host.dialog.confirms());

		it.each([
			{ action: "Stage Lines (1)", diffKind: "unstaged" },
			{ action: "Unstage Lines (1)", diffKind: "staged" },
			{ action: "Discard Lines (1)", diffKind: "unstaged" },
		] as const)(
			"lets go of the lines $action acted on",
			async ({ action, diffKind }) => {
				const refetched = vi.fn(async () => {});
				await renderShown({
					diffKind,
					onstagingaction: () => stagingCompletion(refetched),
				});
				await pressLine("new twenty");

				await fireEvent.click(screen.getByRole("button", { name: action }));

				await waitFor(() => expect(refetched).toHaveBeenCalled());
				await waitFor(() =>
					expect(screen.queryByRole("button", { name: action })).toBeNull(),
				);
			},
		);
	});

	describe("when a line action fails", () => {
		beforeEach(() => host.dialog.confirms());

		it.each([
			{
				action: "Stage Lines (1)",
				command: "stage_lines",
				diffKind: "unstaged",
			},
			{
				action: "Unstage Lines (1)",
				command: "unstage_lines",
				diffKind: "staged",
			},
			{
				action: "Discard Lines (1)",
				command: "discard_lines",
				diffKind: "unstaged",
			},
		] as const)(
			"keeps the lines selected for another try after $action",
			async ({ action, command, diffKind }) => {
				host.refuses(command, {
					code: "git_error",
					message: "index.lock exists",
				});
				await renderShown({ diffKind });
				await pressLine("new twenty");

				await fireEvent.click(screen.getByRole("button", { name: action }));

				await waitFor(() =>
					expect(toastsShown()).toEqual([
						{ message: "index.lock exists", kind: "error" },
					]),
				);
				expect(screen.getByRole("button", { name: action })).toBeTruthy();
			},
		);
	});
});
