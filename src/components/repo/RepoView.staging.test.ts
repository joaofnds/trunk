import { fireEvent, screen, within } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { changedFile } from "../../__tests__/helpers/changed-file.js";
import { COMPOSER } from "../../__tests__/helpers/composer-parts.js";
import { DIFF_LINE } from "../../__tests__/helpers/diff-parts.js";
import { makeFile, refsOf } from "../../__tests__/helpers/factories.js";
import { aBranchName } from "../../__tests__/helpers/git-names.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepoViewFiles } from "../../__tests__/helpers/repo/repo-view-files.js";
import { loadedFile } from "../../__tests__/helpers/repo-view-host.js";
import { toasts } from "../../lib/toast.svelte.js";
import RepoView from "./RepoView.svelte";

let host: RepoViewFiles;

beforeEach(() => {
	host = RepoViewFiles.untilTestEnds();
});

describe(RepoView, () => {
	it("names the checked-out branch before it has a commit", async () => {
		host.seedResponse(
			"list_refs",
			refsOf({ head_branch: aBranchName("trunk") }),
		);

		await host.openRepository();

		expect(await screen.findByRole("button", { name: "trunk" })).toBeVisible();
	});

	describe("staging diff", () => {
		const file = loadedFile("notes", "initial content");
		const notes = makeFile(file.path);

		it("keeps a file's diff open when its row is clicked again", async () => {
			await host.openUnstagedFile(file);

			await fireEvent.click(screen.getByRole("option", { name: /notes\.txt/ }));
			await repliesShown();

			expect(screen.getByText("initial content")).toBeVisible();
		});

		it("hides the unstaged hunks while Stage All loads the staged diff", async () => {
			await host.openUnstagedFile(file);
			const staged = host.holdNextReply("diff_staged");
			const action = host.holdNextReply("stage_all");

			await fireEvent.click(
				screen.getByRole("button", { name: "Stage all changes" }),
			);
			await action.entered;
			host.seedStatus({ staged: [notes] });
			action.release();
			await staged.entered;

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			expect(screen.queryByText("initial content")).toBeNull();
			expect(screen.queryByRole("button", { name: "Stage hunk" })).toBeNull();
			expect(screen.queryByRole("button", { name: "Unstage hunk" })).toBeNull();

			staged.release(loadedFile("notes", "staged version"));

			expect(await screen.findByText("staged version")).toBeVisible();
			expect(
				screen.getByRole("button", { name: "Unstage hunk" }),
			).toBeVisible();
		});

		it("closes the diff when Stage All leaves the file in neither list", async () => {
			await host.openUnstagedFile(file);
			const action = host.holdNextReply("stage_all");
			host.seedResponse("diff_staged", loadedFile("notes", "staged version"));

			await fireEvent.click(
				screen.getByRole("button", { name: "Stage all changes" }),
			);
			await action.entered;
			host.seedStatus({});
			action.release();
			await repliesShown();

			expect(screen.queryByText("initial content")).toBeNull();
			expect(screen.queryByRole("button", { name: "Stage file" })).toBeNull();
			expect(screen.queryByText("staged version")).toBeNull();
		});

		it("keeps the last unstaged file open in the staged list when it is staged", async () => {
			await host.openUnstagedFile(file);
			const action = host.holdNextReply("stage_file");
			host.seedResponse("diff_staged", loadedFile("notes", "staged version"));
			const unstaged = within(screen.getByTestId("staging-unstaged-section"));

			await fireEvent.click(
				unstaged.getByRole("button", { name: "Stage file" }),
			);
			expect(await action.entered).toMatchObject({ filePath: file.path });
			host.seedStatus({ staged: [notes] });
			action.release();

			expect(await screen.findByText("staged version")).toBeVisible();
			expect(screen.queryByText("initial content")).toBeNull();
		});

		it("keeps a file open when staging its only shown hunk leaves a hidden change", async () => {
			const next = makeFile("next.txt");
			await host.openUnstagedFile(file, { neighbors: [next] });
			const action = host.holdNextReply("stage_hunk");
			const staged = within(screen.getByTestId("staging-staged-section"));

			await fireEvent.click(screen.getByRole("button", { name: "Stage hunk" }));
			await action.entered;
			host.seedResponse("diff_unstaged", changedFile([], file.path));
			host.seedStatus({ unstaged: [notes, next], staged: [notes] });
			action.release({ file_still_changed: true });
			await staged.findByText(file.path);
			await repliesShown();

			expect(screen.queryByText("initial content")).toBeNull();
			const actions = screen.getByRole("group", { name: "File actions" });
			expect(
				within(actions).getByRole("button", { name: "Stage file" }),
			).toBeVisible();
			expect(screen.getByTestId("diff-path")).toHaveAttribute(
				"data-path",
				file.path,
			);
			expect(
				host.requests.filter(
					({ cmd, args }) =>
						cmd === "diff_unstaged" && args.filePath === next.path,
				),
			).toEqual([]);
		});

		describe("when Escape lands on a line selection", () => {
			it.each(["hunk", "full"] as const)(
				"clears the %s selection and keeps the diff open on the first Escape",
				async (mode) => {
					expect(await host.openSelection(file, mode)).toHaveClass(
						"in-selection",
					);

					await fireEvent.keyDown(document.body, { key: "Escape" });

					expect(
						screen.getByText("initial content").closest(DIFF_LINE),
					).not.toHaveClass("in-selection");
				},
			);

			it.each(["hunk", "full"] as const)(
				"closes the %s diff on the next Escape",
				async (mode) => {
					expect(await host.openSelection(file, mode)).toHaveClass(
						"in-selection",
					);
					await fireEvent.keyDown(document.body, { key: "Escape" });

					await fireEvent.keyDown(document.body, { key: "Escape" });

					expect(screen.queryByText("initial content")).toBeNull();
				},
			);

			it("keeps the full file selection while an editable field has focus", async () => {
				expect(await host.openSelection(file, "full")).toHaveClass(
					"in-selection",
				);
				const field = screen.getByRole("textbox", {
					name: "Filter branches, tags, stashes",
				});
				field.focus();

				await fireEvent.keyDown(field, { key: "Escape" });

				expect(
					screen.getByText("initial content").closest(DIFF_LINE),
				).toHaveClass("in-selection");
			});
		});

		it("keeps the newest staging mode when superseded requests settle later", async () => {
			const { rerender } = await host.openUnstagedFile(file);
			const full = host.holdNextReply("diff_unstaged");
			const hunk = host.holdNextReply("diff_unstaged");
			await rerender({ contentMode: "full" });
			expect(await full.entered).toMatchObject({
				options: { showFullFile: true },
			});

			await rerender({ contentMode: "hunk" });
			expect(screen.queryByText("Loading diff…")).toBeNull();
			full.release(loadedFile("notes", "stale content"));
			expect(await hunk.entered).toMatchObject({
				options: { showFullFile: false },
			});
			expect(screen.queryByText("stale content")).toBeNull();
			hunk.release(loadedFile("notes", "fresh content"));

			expect(await screen.findByText("fresh content")).toBeVisible();
			expect(screen.queryByText("stale content")).toBeNull();
		});

		it("ignores a stale staging failure while the newest mode is loading", async () => {
			const { rerender } = await host.openUnstagedFile(file);
			const full = host.holdNextReply("diff_unstaged");
			const hunk = host.holdNextReply("diff_unstaged");
			await rerender({ contentMode: "full" });
			expect(await full.entered).toMatchObject({
				options: { showFullFile: true },
			});

			await rerender({ contentMode: "hunk" });
			full.reject({
				code: "git_error",
				message: "stale full-file load failed",
			});
			expect(await hunk.entered).toMatchObject({
				options: { showFullFile: false },
			});

			expect(screen.queryByText("Could not load diff")).toBeNull();
			hunk.release(loadedFile("notes", "fresh content"));
			expect(await screen.findByText("fresh content")).toBeVisible();
		});

		it.each([
			{
				outcome: "succeeds",
				finish: (reply: ReturnType<typeof host.holdNextReply>) =>
					reply.release([loadedFile("notes", "stale comment")]),
			},
			{
				outcome: "fails",
				finish: (reply: ReturnType<typeof host.holdNextReply>) =>
					reply.reject({
						code: "git_error",
						message: "stale comment load failed",
					}),
			},
		])(
			"ignores a superseded Comment file read when it $outcome",
			async ({ finish }) => {
				const { rerender } = await host.openUnstagedFile(file);
				const comment = host.holdNextReply("diff_unstaged");
				await fireEvent.click(
					screen.getByRole("button", { name: "Comment file" }),
				);
				expect(await comment.entered).toMatchObject({
					options: { showFullFile: true },
				});
				const current = host.holdNextReply("diff_unstaged");
				await rerender({ contentMode: "full" });
				expect(await current.entered).toMatchObject({
					options: { showFullFile: true },
				});
				current.release(loadedFile("notes", "new full file"));
				await screen.findByText("new full file");

				finish(comment);
				await repliesShown();

				expect(screen.getByText("new full file")).toBeVisible();
				expect(toasts.items).toEqual([]);
				expect(document.querySelector(COMPOSER)).toBeNull();
			},
		);

		it("withholds the staging payload when the current mode reload fails", async () => {
			const { rerender } = await host.openUnstagedFile(file);
			const full = host.holdNextReply("diff_unstaged");

			await rerender({ contentMode: "full" });
			await full.entered;
			full.reject({ code: "git_error", message: "full file unavailable" });

			expect(await screen.findByText("Could not load diff")).toBeVisible();
			expect(screen.queryByText("initial content")).toBeNull();
		});

		it("shows a retryable error when the first staging load fails", async () => {
			host.seedStatus({ unstaged: [notes] });
			const diff = host.holdNextReply("diff_unstaged");
			await host.openRepository();

			await fireEvent.click(await screen.findByText(file.path));
			await diff.entered;
			diff.reject({ code: "git_error", message: "first load failed" });

			expect(await screen.findByText("Could not load diff")).toBeVisible();
			expect(screen.getByText("first load failed")).toBeVisible();
			expect(screen.getByRole("button", { name: "Retry" })).toBeVisible();
		});

		it("ignores an empty staging response after the selected target changes", async () => {
			host.seedStatus({ unstaged: [notes, makeFile("other.txt")] });
			const first = host.holdNextReply(
				"diff_unstaged",
				(args) => args.filePath === file.path,
			);
			const second = host.holdNextReply(
				"diff_unstaged",
				(args) => args.filePath === "other.txt",
			);
			await host.openRepository();
			await fireEvent.click(await screen.findByText(file.path));
			await first.entered;

			await fireEvent.click(screen.getByText("other.txt"));
			first.release(null);
			await second.entered;

			expect(await screen.findByText("Loading diff…")).toBeVisible();
			second.release(loadedFile("other", "second target"));
			expect(await screen.findByText("second target")).toBeVisible();
			expect(
				screen.queryByText("Select a file or commit to view its diff"),
			).toBeNull();
		});
	});
});
