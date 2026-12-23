import { fireEvent, screen, waitFor, within } from "@testing-library/svelte";
import { tick } from "svelte";
import {
	afterEach,
	beforeEach,
	describe,
	expect,
	it,
	onTestFinished,
	vi,
} from "vitest";
import { makeMergeSides } from "../__tests__/helpers/factories.js";
import { repliesShown } from "../__tests__/helpers/replies-shown.js";
import {
	clickCommit,
	commitRow,
	detailFor,
	fileDiff,
	RepoViewHost,
} from "../__tests__/helpers/repo-view-host.js";
import { aSessionCommit } from "../__tests__/helpers/session-commit-fixture.js";
import { getCommitDraft } from "../lib/commit-drafts.js";
import { COMMIT_READ_MOMENT_MS } from "../lib/commit-selection.svelte.js";
import type { TrunkError } from "../lib/invoke.js";
import { toasts } from "../lib/toast.svelte.js";

let host: RepoViewHost;

beforeEach(() => {
	host = new RepoViewHost();
	host.install();
});

afterEach(() => host.dispose());

describe("RepoView commit selection", () => {
	it("keeps the open file through a commit that could not be read", async () => {
		await host.openRepository();
		await host.openFileOf("third");
		const detail = host.holdNextReply("get_commit_detail");
		await clickCommit("second");
		await detail.entered;

		detail.reject({ code: "git_error", message: "commit unavailable" });
		await repliesShown();
		await host.selectCommit("first");

		expect(await screen.findByText("first file content")).toBeVisible();
	});

	it("keeps a newer row selection after an older ref lookup resolves", async () => {
		host.seedBranch();
		await host.openRepository();
		const ref = host.holdNextReply("resolve_ref");
		await fireEvent.click(await screen.findByText("topic"));
		await ref.entered;
		await host.selectCommit("second");
		await screen.findByText("second.txt");

		host.seedCommit("first");
		ref.release("first");
		await repliesShown();

		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"second change",
		);
	});

	it("does not scroll an obsolete ref selection after its metadata finishes", async () => {
		host.seedBranch();
		const view = await host.openRepository();
		const scrolls = recordGraphScrolls(view.container);
		const detail = host.holdNextReply("get_commit_detail");
		host.seedCommit("first");
		await fireEvent.click(await screen.findByText("topic"));
		await detail.entered;
		await host.selectCommit("second");
		await screen.findByText("second.txt");

		detail.release(detailFor("first"));
		await repliesShown();

		expect(scrolls).toEqual([]);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("keeps the selected commit when its ref is clicked again", async () => {
		host.seedBranch();
		await host.openRepository();
		host.seedCommit("first");
		await fireEvent.click(await screen.findByText("topic"));
		await screen.findByText("first.txt");

		await fireEvent.click(screen.getByText("topic"));
		await repliesShown();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
	});

	it("shows the open diff over the review panel when the selected commit's ref is clicked", async () => {
		host.seedBranch();
		const view = await host.openRepository();
		host.seedCommit("first");
		await fireEvent.click(await screen.findByText("topic"));
		await fireEvent.click(await screen.findByText("first.txt"));
		await screen.findByText("first file content");
		await view.rerender({ reviewActive: true });
		const reviewPanelPrompt = await screen.findByText(/Comment on a file/);

		await fireEvent.click(screen.getByText("topic"));
		await repliesShown();

		expect(reviewPanelPrompt).not.toBeVisible();
		expect(screen.getByText("first file content")).toBeVisible();
	});

	it("does not scroll an obsolete review jump after its metadata finishes", async () => {
		host.seedResponse("list_session_commits", [
			aSessionCommit({
				oid: "first",
				short_oid: "first",
				summary: "first change",
			}),
		]);
		const view = await host.openRepository();
		await view.rerender({
			reviewActive: true,
			onleavereview: () => void view.rerender({ reviewActive: false }),
		});
		const detail = host.holdNextReply("get_commit_detail");
		host.seedCommit("first");
		await fireEvent.click(await screen.findByLabelText("Jump to commit first"));
		await detail.entered;
		await screen.findAllByTestId("commit-row");
		const scrolls = recordGraphScrolls(view.container);
		await host.selectCommit("second");
		await screen.findByText("second.txt");

		detail.release(detailFor("first"));
		await repliesShown();

		expect(scrolls).toEqual([]);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("keeps a ref navigation that is still resolving when the search answers", async () => {
		host.seedBranch();
		await host.openRepository();
		const searchReply = host.holdNextReply("search_commits");
		const ref = host.holdNextReply("resolve_ref");
		await startSearch("change");
		await searchReply.entered;

		await fireEvent.click(screen.getByText("topic"));
		await ref.entered;
		host.seedCommit("second");
		searchReply.release([{ oid: "second" }]);
		await repliesShown();

		expect(screen.getByText("1 of 1")).toBeVisible();
		expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
		host.seedCommit("first");
		ref.release("first");
		expect(await screen.findByText("first.txt")).toBeVisible();
	});

	it("keeps the detail pane cleared when a search answers after Escape", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const searchReply = host.holdNextReply("search_commits");
		await startSearch("change");
		await searchReply.entered;
		host.seedCommit("second");

		screen.getByPlaceholderText("Search commits…").blur();
		await fireEvent.keyDown(window, { key: "Escape" });
		searchReply.release([{ oid: "second" }]);
		await repliesShown();

		expect(screen.getByText("1 of 1")).toBeVisible();
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it.each(["Next match", "Enter"])(
		"keeps the sole search result selected after $0",
		async (gesture) => {
			await host.openRepository();
			host.seedCommit("first");
			host.seedResponse("search_commits", [{ oid: "first" }]);
			await host.emit("search-toggle", null);
			const search = await screen.findByPlaceholderText("Search commits…");
			vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
			await fireEvent.input(search, { target: { value: "first" } });
			await vi.advanceTimersByTimeAsync(200);
			vi.useRealTimers();
			await screen.findByText("first.txt");

			if (gesture === "Enter")
				await fireEvent.keyDown(search, { key: "Enter" });
			else
				await fireEvent.click(
					screen.getByRole("button", { name: "Next match" }),
				);
			await repliesShown();

			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		},
	);

	it("shows usable files and details before optional statistics finish", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await host.openRepository();

		await host.selectCommit("first");
		await statistics.entered;

		expect(await screen.findByText("first.txt")).toBeVisible();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(
			within(screen.getByTestId("commit-detail")).queryByText("+17"),
		).toBeNull();
	});

	it("opens the selected commit's file while its statistics are pending", async () => {
		host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");

		await fireEvent.click(await screen.findByText("first.txt"));

		expect(await screen.findByText("first file content")).toBeVisible();
	});

	it("adds statistics to the already usable selected commit", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");

		statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });

		expect(
			await within(screen.getByTestId("commit-detail")).findByText("+17"),
		).toBeVisible();
	});

	it("shows a pressed commit as selected before its metadata arrives, over the details it had", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await within(await screen.findByTestId("commit-detail")).findByText("+17");
		const files = host.holdNextReply("list_commit_files");

		await host.selectCommit("second");
		await files.entered;
		await repliesShown();

		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
		expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("shows a pressed commit as selected before its metadata arrives, with none selected before", async () => {
		await host.openRepository();
		const detail = host.holdNextReply("get_commit_detail");

		await host.selectCommit("second");
		await detail.entered;

		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it("says nothing of its own before the details of the first commit pressed", async () => {
		await host.openRepository();
		const said = recordStatuses();

		await host.selectCommit("second");
		await screen.findByText("second.txt");

		expect(said).toEqual([]);
	});

	it("stops showing the uncommitted changes as selected once a commit is pressed", async () => {
		host.seedResponse("get_dirty_counts", {
			staged: 1,
			unstaged: 0,
			conflicted: 0,
		});
		await host.openRepository();
		const uncommittedChanges = (await screen.findByText("// WIP")).closest(
			'[data-testid="commit-row"]',
		) as HTMLElement;
		const detail = host.holdNextReply("get_commit_detail");

		await host.selectCommit("second");
		await detail.entered;

		expect(uncommittedChanges).toHaveAttribute("aria-selected", "false");
	});

	it("selects the commit pressed last while an earlier press still loads", async () => {
		await host.openRepository();
		const earlier = host.holdNextReply("get_commit_detail");
		await host.selectCommit("second");
		await earlier.entered;

		await host.selectCommit("third");
		await screen.findByText("third.txt");
		earlier.release(detailFor("second"));
		await repliesShown();

		expect(commitRow("third")).toHaveAttribute("aria-selected", "true");
		expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
	});

	describe("when the pressed commit's metadata is refused", () => {
		const refusal: TrunkError = {
			code: "git_error",
			message: "The object could not be read.",
		};

		it("returns the selection to the commit it was on and says why", async () => {
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;

			detail.reject(refusal);
			await repliesShown();

			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
			expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
			expect(toasts.items.map(({ message }) => message)).toEqual([
				"The object could not be read.",
			]);
		});

		it("selects no commit when none was selected before", async () => {
			await host.openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;

			detail.reject(refusal);
			await repliesShown();

			expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
			expect(screen.queryByTestId("commit-detail")).toBeNull();
		});

		it("reads the commit again when it is pressed again", async () => {
			await host.openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;
			detail.reject(refusal);
			await repliesShown();

			await clickCommit("second");

			expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
		});

		describe("because the connection to its machine ended before it answered", () => {
			const ended: TrunkError = {
				code: "connection_ended",
				message: "The connection to delta ended before it answered.",
			};

			it("keeps the commit selected and says it opens once the machine answers", async () => {
				const { connections } = await host.openRepository({
					repoPath: "tailnet://delta/repo",
				});
				await host.selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				await host.selectCommit("second");
				await detail.entered;

				connections.heard({
					machine: "delta",
					connected: false,
					reason: null,
					needs_a_change: false,
				});
				detail.reject(ended);
				await repliesShown();

				expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
				expect(
					screen
						.getByText("Commit second opens once delta answers.")
						.closest('[role="status"]'),
				).not.toBeNull();
				expect(toasts.items).toEqual([]);
			});

			it("reads it again at once while the machine is still connected", async () => {
				await host.openRepository({ repoPath: "tailnet://delta/repo" });
				await host.selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				await host.selectCommit("second");
				await detail.entered;

				detail.reject(ended);
				await repliesShown();

				expect(screen.getByTestId("commit-detail")).toHaveTextContent(
					"second change",
				);
				expect(toasts.items).toEqual([]);
			});

			it("says the commit could not be read when the read made again ends too", async () => {
				await host.openRepository({ repoPath: "tailnet://delta/repo" });
				await host.selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				const again = host.holdNextReply("get_commit_detail");
				await host.selectCommit("second");
				await detail.entered;
				detail.reject(ended);
				await again.entered;

				again.reject(ended);
				await repliesShown();

				expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
				expect(toasts.items.map((toast) => toast.message)).toEqual([
					ended.message,
				]);
			});
		});
	});

	describe("when the pressed commit's read outlasts a moment", () => {
		it("says it is loading that commit in place of the details it showed", async () => {
			const { scheduler } = await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();

			expect(screen.getByRole("status")).toHaveTextContent(
				"Loading commit second…",
			);
			expect(screen.queryByTestId("commit-detail")).toBeNull();
		});

		it("says so with no commit selected before", async () => {
			const { scheduler } = await host.openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);

			expect(await screen.findByText("Loading commit second…")).toHaveRole(
				"status",
			);
		});

		it("says nothing else on the way to it with no commit selected before", async () => {
			const { scheduler } = await host.openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			const said = recordStatuses();
			await host.selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await screen.findByText("Loading commit second…");

			expect(said).toEqual(["Loading commit second…"]);
		});

		it("shows the details once they arrive", async () => {
			const { scheduler } = await host.openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();

			detail.release(detailFor("second"));

			expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
			expect(screen.queryByRole("status")).toBeNull();
		});

		it("goes from the sign to the details with nothing else said between", async () => {
			const { scheduler } = await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();
			const said = recordStatuses();

			detail.release(detailFor("second"));
			await screen.findByText("second.txt");

			expect(said).toEqual([]);
		});

		it("names the commit pressed last", async () => {
			const { scheduler } = await host.openRepository();
			const earlier = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await earlier.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();
			const later = host.holdNextReply("get_commit_detail");

			await host.selectCommit("third");
			await later.entered;

			expect(await screen.findByText("Loading commit third…")).toHaveRole(
				"status",
			);
		});

		it("steps to the commit under the loading one on J", async () => {
			const { scheduler } = await host.openRepository();
			const pressed = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await pressed.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await screen.findByText("Loading commit second…");
			const stepped = host.holdNextReply("get_commit_detail");
			host.seedCommit("third");

			await fireEvent.keyDown(window, { key: "j" });
			await stepped.entered;

			expect(commitRow("third")).toHaveAttribute("aria-selected", "true");
		});

		it("selects no commit once closed", async () => {
			const { scheduler } = await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
			await tick();

			await fireEvent.click(
				screen.getByRole("button", { name: "Close commit detail" }),
			);

			expect(screen.queryByRole("status")).toBeNull();
			expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
			expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
		});

		describe("with a file of the commit it showed open", () => {
			it("says the diff is loading in place of that file", async () => {
				const { scheduler } = await host.openRepository();
				await host.openFileOf("first");
				const detail = host.holdNextReply("get_commit_detail");
				host.seedCommit("second");
				await fireEvent.keyDown(window, { key: "j" });
				await detail.entered;

				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				expect(screen.getByText("Loading diff…")).toBeVisible();
				expect(screen.queryByText("first file content")).toBeNull();
			});

			it("says so in place of the sign of a commit that changes no file", async () => {
				const { scheduler } = await host.openRepository();
				await host.openFileOf("first");
				host.seedCommit("second");
				host.seedResponse("list_commit_files", []);
				await fireEvent.keyDown(window, { key: "j" });
				await screen.findByText("This commit has no changes");
				const detail = host.holdNextReply("get_commit_detail");
				host.seedCommit("third");
				await fireEvent.keyDown(window, { key: "j" });
				await detail.entered;

				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				expect(screen.getByText("Loading diff…")).toBeVisible();
			});

			it("goes on showing the file of a comparison made since", async () => {
				const { scheduler } = await host.openRepository();
				await host.openFileOf("first");
				const pressed = host.holdNextReply("get_commit_detail");
				await host.selectCommit("third");
				await pressed.entered;
				await host.compareCommit("third", "fourth", [fileDiff("comparison")]);
				await host.openComparisonFile("comparison", "compared content");

				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				expect(screen.getByText("compared content")).toBeVisible();
			});

			describe("when the read is refused", () => {
				it("shows that file again", async () => {
					const { scheduler } = await host.openRepository();
					await host.openFileOf("first");
					const detail = host.holdNextReply("get_commit_detail");
					host.seedCommit("second");
					await fireEvent.keyDown(window, { key: "j" });
					await detail.entered;
					scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
					await tick();

					detail.reject({
						code: "git_error",
						message: "The object could not be read.",
					});

					expect(await screen.findByText("first file content")).toBeVisible();
					expect(screen.queryByText("Loading diff…")).toBeNull();
				});
			});
		});

		describe("when the read is refused", () => {
			const refusal: TrunkError = {
				code: "git_error",
				message: "The object could not be read.",
			};

			it("shows the details of the commit the selection returns to", async () => {
				const { scheduler } = await host.openRepository();
				await host.selectCommit("first");
				await screen.findByText("first.txt");
				const detail = host.holdNextReply("get_commit_detail");
				await host.selectCommit("second");
				await detail.entered;
				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();

				detail.reject(refusal);

				expect(await screen.findByTestId("commit-detail")).toHaveTextContent(
					"first change",
				);
				expect(screen.queryByRole("status")).toBeNull();
			});

			it("gives the next press its own moment", async () => {
				const { scheduler } = await host.openRepository();
				const refused = host.holdNextReply("get_commit_detail");
				await host.selectCommit("second");
				await refused.entered;
				scheduler.advanceBy(COMMIT_READ_MOMENT_MS);
				await tick();
				refused.reject(refusal);
				await repliesShown();
				const again = host.holdNextReply("get_commit_detail");

				await clickCommit("second");
				await again.entered;
				scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
				await tick();

				expect(screen.queryByRole("status")).toBeNull();
			});
		});
	});

	describe("when the pressed commit's read is over within a moment", () => {
		it("goes on showing the details it showed while the read is under way", async () => {
			const { scheduler } = await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
			await tick();

			expect(screen.queryByRole("status")).toBeNull();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
		});

		it("goes on showing the file it showed while the read is under way", async () => {
			const { scheduler } = await host.openRepository();
			await host.openFileOf("first");
			const detail = host.holdNextReply("get_commit_detail");
			host.seedCommit("second");
			await fireEvent.keyDown(window, { key: "j" });
			await detail.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
			await tick();

			expect(screen.getByText("first file content")).toBeVisible();
		});

		it("gives the next press its own moment", async () => {
			const { scheduler } = await host.openRepository();
			const detail = host.holdNextReply("get_commit_detail");
			await host.selectCommit("second");
			await detail.entered;
			scheduler.advanceBy(COMMIT_READ_MOMENT_MS / 2);
			detail.release(detailFor("second"));
			await screen.findByText("second.txt");
			const later = host.holdNextReply("get_commit_detail");
			await host.selectCommit("third");
			await later.entered;

			scheduler.advanceBy(COMMIT_READ_MOMENT_MS - 1);
			await tick();

			expect(screen.queryByRole("status")).toBeNull();
		});
	});

	it("keeps a newer working-file selection when pending commit metadata arrives", async () => {
		host.seedResponse("get_status", {
			unstaged: [{ path: "working.txt", status: "Modified", is_binary: false }],
			staged: [],
			conflicted: [],
		});
		host.seedResponse("diff_unstaged", [fileDiff("working")]);
		await host.openRepository();
		await screen.findByText("working.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await host.selectCommit("first");
		await detail.entered;

		await fireEvent.click(screen.getByText("working.txt"));
		await screen.findByText("working file content");
		detail.release(detailFor("first"));
		await repliesShown();

		expect(screen.getByText("working file content")).toBeVisible();
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it("keeps a newly opened displayed-commit file when pending metadata arrives", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await host.selectCommit("second");
		await detail.entered;
		host.seedResponse("diff_commit_file", [fileDiff("first")]);

		await fireEvent.click(screen.getByText("first.txt"));
		await screen.findByText("first file content");
		detail.release(detailFor("second"));
		await repliesShown();

		expect(screen.getByText("first file content")).toBeVisible();
		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
	});

	it("keeps a current-source file selected after pending commit metadata arrives", async () => {
		host.seedResponse("list_tracked_files", [
			{ path: "current.txt", changed: false },
		]);
		host.seedResponse("open_current_file", [fileDiff("current")]);
		const view = await host.openRepository();
		const detail = host.holdNextReply("get_commit_detail");
		await host.selectCommit("first");
		await detail.entered;
		await view.rerender({ reviewActive: true });
		await fireEvent.click(await screen.findByText(/Comment on a file/));

		await fireEvent.click(
			await screen.findByRole("option", { name: "current.txt" }),
		);
		await screen.findByText("current file content");
		detail.release(detailFor("first"));
		await repliesShown();
		await view.rerender({ reviewActive: false });
		await screen.findByRole("button", { name: "Commit" });

		expect(screen.getByText("current file content")).toBeVisible();
		expect(screen.queryByTestId("commit-detail")).toBeNull();
	});

	it("compares against the displayed selection from its context menu", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const pending = host.holdNextReply("get_commit_detail");
		await host.selectCommit("second");
		await pending.entered;
		host.seedComparison();
		const base = host.holdNextReply("get_commit_detail");
		const target = host.holdNextReply("get_commit_detail");
		await fireEvent.contextMenu(commitRow("second"));
		await waitFor(() =>
			expect(host.contextMenu.items()).toContainEqual({
				label: "Compare with selected commit",
				enabled: true,
			}),
		);

		host.contextMenu.choose("Compare with selected commit");
		await repliesShown();

		expect(
			host.requests.filter(({ cmd }) => cmd === "list_compare_files").at(-1)
				?.args,
		).toMatchObject({ baseOid: "first", targetOid: "second" });
		base.release(detailFor("first"));
		target.release(detailFor("second"));
		await screen.findByTestId("compare-header");
		pending.release(detailFor("second"));
		await repliesShown();
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"first change",
		);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"second change",
		);
	});

	it("keeps a newer comparison when an earlier plain selection finishes", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.compareCommit("first", "second");
		const pending = host.holdNextReply("get_commit_detail");
		await host.selectCommit("third");
		await pending.entered;
		await host.compareCommit("third", "fourth");

		pending.release(detailFor("third"));
		await repliesShown();

		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"third change",
		);
		expect(screen.getByTestId("compare-header")).toHaveTextContent(
			"fourth change",
		);
	});

	it.each([
		{ key: "ArrowDown", start: "first", end: "third" },
		{ key: "j", start: "first", end: "third" },
		{ key: "ArrowUp", start: "third", end: "first" },
		{ key: "k", start: "third", end: "first" },
	])(
		"advances twice with $key while metadata is pending",
		async ({ key, start, end }) => {
			await host.openRepository();
			await host.selectCommit(start);
			await screen.findByText(`${start}.txt`);
			const second = host.holdNextReply("get_commit_detail");
			const last = host.holdNextReply("get_commit_detail");
			host.seedCommit("second");
			await pressNavigationKey(key);
			await second.entered;

			host.seedCommit(end);
			await pressNavigationKey(key);
			const requested = await last.entered;

			expect(requested).toMatchObject({ oid: end });
			last.release(detailFor(end));
			await screen.findByText(`${end}.txt`);
			second.release(detailFor("second"));
			await repliesShown();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				`${end} change`,
			);
			expect(commitRow(end)).toHaveAttribute("aria-selected", "true");
		},
	);

	it("cancels an unfinished step when navigation returns to the displayed commit", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await within(await screen.findByTestId("commit-detail")).findByText("+17");
		const detail = host.holdNextReply("get_commit_detail");
		const statistics = host.holdNextReply("commit_stat");
		host.seedCommit("second");
		await pressNavigationKey("j");
		await detail.entered;

		await pressNavigationKey("k");
		detail.release(detailFor("second"));
		statistics.release({ files_changed: 1, insertions: 23, deletions: 2 });
		await repliesShown();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	it("finishes the displayed commit's statistics after a pending step is cancelled", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		host.seedCommit("second");
		await pressNavigationKey("j");
		await detail.entered;
		await pressNavigationKey("k");

		statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await repliesShown();

		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	it("keeps details closed after an unfinished selection completes", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await host.selectCommit("second");
		await detail.entered;

		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		detail.release(detailFor("second"));
		await repliesShown();

		expect(screen.queryByTestId("commit-detail")).toBeNull();
		expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		expect(commitRow("second")).toHaveAttribute("aria-selected", "false");
	});

	it("keeps a pending target selected when that row is clicked again", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		const detail = host.holdNextReply("get_commit_detail");
		await host.selectCommit("second");
		await detail.entered;

		await clickCommit("second");
		detail.release(detailFor("second"));
		await repliesShown();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"second change",
		);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("returns to the uncommitted changes when their row is clicked", async () => {
		host.seedResponse("get_dirty_counts", {
			staged: 1,
			unstaged: 0,
			conflicted: 0,
		});
		await host.openRepository();
		const uncommittedChanges = (await screen.findByText("// WIP")).closest(
			'[data-testid="commit-row"]',
		) as HTMLElement;
		await host.selectCommit("first");
		await screen.findByText("first.txt");

		await fireEvent.click(uncommittedChanges);
		await repliesShown();

		expect(screen.queryByTestId("commit-detail")).toBeNull();
		expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
	});

	describe("the uncommitted changes' message", () => {
		const DRAFT = "fix: draft";

		beforeEach(() => {
			host.seedResponse("get_dirty_counts", {
				staged: 1,
				unstaged: 0,
				conflicted: 0,
			});
		});

		function draftSummary(): HTMLInputElement {
			return screen.getByTestId("commit-form-subject") as HTMLInputElement;
		}

		async function typeDraftSummary(text: string): Promise<void> {
			await screen.findByTestId("commit-form-subject");
			await fireEvent.input(draftSummary(), { target: { value: text } });
		}

		function wipMessage(): Promise<HTMLElement> {
			return screen.findByRole("button", { name: /edit commit summary/ });
		}

		async function clickWipMessage(): Promise<void> {
			await fireEvent.click(await wipMessage());
			await repliesShown();
		}

		it("focuses the draft's summary from a selected commit", async () => {
			await host.openRepository();
			await typeDraftSummary(DRAFT);
			await host.selectCommit("first");
			await screen.findByText("first.txt");

			await clickWipMessage();

			expect(document.activeElement).toBe(draftSummary());
			expect(draftSummary().value).toBe(DRAFT);
		});

		it("opens the collapsed detail pane before focusing the draft's summary", async () => {
			const view = await host.openRepository({ rightPaneCollapsed: true });
			const inertAtFocus: boolean[] = [];
			draftSummary().addEventListener("focus", (e) => {
				const field = e.target as HTMLElement;
				inertAtFocus.push(
					[...ancestorsOf(field)].some((node) => node.inert === true),
				);
			});

			await clickWipMessage();

			expect(view.rightPaneChanges).toEqual([false]);
			expect(inertAtFocus).toEqual([false]);
			expect(document.activeElement).toBe(draftSummary());
		});

		it("shows its pencil while the draft's summary has the focus", async () => {
			await host.openRepository();

			await clickWipMessage();

			expect(screen.getByTestId("wip-edit-mark")).toHaveClass("text-accent");
		});

		it("keeps an amend being written across a look at a commit", async () => {
			host.seedResponse("get_head_commit_message", {
				oid: "head-oid",
				subject: "feat: as committed",
				body: null,
			});
			await host.openRepository();
			const uncommittedChanges = (await screen.findByText("// WIP")).closest(
				'[data-testid="commit-row"]',
			) as HTMLElement;
			await fireEvent.click(await screen.findByRole("tab", { name: "Amend" }));
			await repliesShown();
			await fireEvent.input(draftSummary(), {
				target: { value: "feat: as amended" },
			});
			await host.selectCommit("first");
			await screen.findByText("first.txt");

			await fireEvent.click(uncommittedChanges);
			await repliesShown();

			expect(screen.getByRole("tab", { name: "Amend" })).toHaveAttribute(
				"aria-selected",
				"true",
			);
			expect(draftSummary().value).toBe("feat: as amended");
		});

		it("saves the draft typed just before the view closes", async () => {
			const view = await host.openRepository();
			await typeDraftSummary("feat: last words");

			view.unmount();
			await repliesShown();

			expect(await getCommitDraft("/repo")).toEqual({
				subject: "feat: last words",
				body: "",
			});
		});

		it("saves no draft cleared just before the view closes", async () => {
			const view = await host.openRepository();
			await typeDraftSummary("feat: changed my mind");
			await typeDraftSummary("");

			view.unmount();
			await repliesShown();

			expect(await getCommitDraft("/repo")).toBeNull();
		});

		it("reads the draft's summary as it is typed", async () => {
			await host.openRepository();

			await typeDraftSummary("feat: live label");

			expect(await wipMessage()).toHaveTextContent("feat: live label");
		});
	});

	describe("on Escape", () => {
		it("deselects the selected commit", async () => {
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");

			await fireEvent.keyDown(window, { key: "Escape" });
			await repliesShown();

			expect(screen.queryByTestId("commit-detail")).toBeNull();
			expect(commitRow("first")).toHaveAttribute("aria-selected", "false");
		});

		it("closes the commit's open file and keeps the commit selected", async () => {
			await host.openRepository();
			await host.selectCommit("first");
			await fireEvent.click(await screen.findByText("first.txt"));
			await screen.findByText("first file content");

			await fireEvent.keyDown(window, { key: "Escape" });
			await repliesShown();

			expect(screen.queryByText("first file content")).toBeNull();
			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		});

		it("leaves the selected commit to a text field that has focus", async () => {
			host.seedBranch();
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");
			await fireEvent.click(
				await screen.findByRole("button", { name: "Create new branch" }),
			);
			const branchName = await screen.findByPlaceholderText("New branch name");
			branchName.focus();

			await fireEvent.keyDown(branchName, { key: "Escape" });
			await repliesShown();

			expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
		});

		it("keeps a conflict resolution being typed in the merge editor", async () => {
			host.seedResponse("get_status", {
				unstaged: [],
				staged: [],
				conflicted: [
					{ path: "README.md", status: "Conflicted", is_binary: false },
				],
			});
			host.seedResponse("get_merge_sides", makeMergeSides());
			await host.openRepository();
			await fireEvent.click(await screen.findByText("README.md"));
			await vi.dynamicImportSettled();
			const output = await screen.findByRole("textbox", {
				name: "Merge output",
			});
			output.focus();
			await fireEvent.input(output, { target: { value: "resolved\n" } });

			await fireEvent.keyDown(output, { key: "Escape" });
			await repliesShown();

			expect(screen.getByRole("textbox", { name: "Merge output" })).toHaveValue(
				"resolved\n",
			);
		});
	});

	it("scrolls to a parent whose link is clicked again while it loads", async () => {
		const view = await host.openRepository();
		host.seedCommit("first");
		host.seedResponse("get_commit_detail", {
			...detailFor("first"),
			parent_oids: ["second"],
		});
		await clickCommit("first");
		const parentLink = await screen.findByTitle(/^Go to parent second/);
		const scrolls = recordGraphScrolls(view.container);
		const detail = host.holdNextReply("get_commit_detail");
		host.seedCommit("second");
		await fireEvent.click(parentLink);
		await detail.entered;

		await fireEvent.click(parentLink);
		detail.release(detailFor("second"));
		await repliesShown();

		expect(scrolls).not.toEqual([]);
		expect(commitRow("second")).toHaveAttribute("aria-selected", "true");
	});

	it("reads a pending commit once when its row is clicked again", async () => {
		await host.openRepository();
		const detail = host.holdNextReply("get_commit_detail");
		await host.selectCommit("second");
		await detail.entered;

		await clickCommit("second");
		detail.release(detailFor("second"));
		await repliesShown();

		expect(
			host.requests.filter((request) => request.cmd === "get_commit_detail"),
		).toHaveLength(1);
	});

	it("keeps the selected commit when its row is clicked again", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");

		await clickCommit("first");
		await repliesShown();

		expect(screen.getByTestId("commit-detail")).toHaveTextContent(
			"first change",
		);
		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
	});

	it("opens a collapsed right pane when the selected commit is clicked again", async () => {
		const collapses: boolean[] = [];
		const view = await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await view.rerender({
			rightPaneCollapsed: true,
			onrightpanecollapsedchange: (collapsed: boolean) =>
				collapses.push(collapsed),
		});

		await clickCommit("first");
		await repliesShown();

		expect(collapses).toEqual([false]);
	});

	it("advances through commit diffs with j while metadata is pending", async () => {
		await host.openRepository();
		await host.selectCommit("first");
		await fireEvent.click(await screen.findByText("first.txt"));
		await screen.findByText("first file content");
		const second = host.holdNextReply("get_commit_detail");
		const third = host.holdNextReply("get_commit_detail");
		host.seedCommit("second");
		await fireEvent.keyDown(window, { key: "j" });
		await second.entered;

		host.seedCommit("third");
		await fireEvent.keyDown(window, { key: "j" });
		expect(await third.entered).toMatchObject({ oid: "third" });
		third.release(detailFor("third"));
		await screen.findByText("third file content");
		second.release(detailFor("second"));
		await repliesShown();

		expect(screen.getByText("third file content")).toBeVisible();
		expect(screen.queryByText("second file content")).toBeNull();
	});

	it("keeps J from moving the selection of a tab in the background", async () => {
		const { rerender } = await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await rerender({ tabActive: false });

		await fireEvent.keyDown(window, { key: "j" });
		await repliesShown();
		await rerender({ tabActive: true });

		expect(commitRow("first")).toHaveAttribute("aria-selected", "true");
	});

	it("keeps the newest selection when an earlier statistic arrives last", async () => {
		const earlierStatistics = host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await host.selectCommit("second");
		await within(await screen.findByTestId("commit-detail")).findByText("+23");

		earlierStatistics.release({
			files_changed: 1,
			insertions: 17,
			deletions: 2,
		});
		await repliesShown();

		const detail = screen.getByTestId("commit-detail");
		expect(detail).toHaveTextContent("second change");
		expect(within(detail).getByText("+23")).toBeVisible();
		expect(within(detail).queryByText("+17")).toBeNull();
	});

	it("keeps a deselected commit closed when its statistics arrive", async () => {
		const statistics = host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");

		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await repliesShown();

		expect(screen.queryByTestId("commit-detail")).toBeNull();
		expect(screen.queryByText("first.txt")).toBeNull();
	});

	it("uses immutable statistics when their commit is selected again", async () => {
		const earlier = host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		host.holdNextReply("commit_stat");
		await host.selectCommit("first");
		await screen.findByText("first.txt");

		earlier.release({ files_changed: 1, insertions: 17, deletions: 2 });
		await repliesShown();

		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	it("keeps valid statistics when an earlier read for the same commit fails", async () => {
		const earlier = host.holdNextReply("commit_stat");
		await host.openRepository();
		await host.selectCommit("first");
		await screen.findByText("first.txt");
		await fireEvent.click(
			screen.getByRole("button", { name: "Close commit detail" }),
		);
		await host.selectCommit("first");
		await within(await screen.findByTestId("commit-detail")).findByText("+17");

		earlier.reject({ code: "git_error", message: "statistics unavailable" });
		await repliesShown();

		expect(
			within(screen.getByTestId("commit-detail")).getByText("+17"),
		).toBeVisible();
	});

	describe("when a read fails", () => {
		it.each(["get_commit_detail", "list_commit_files"] as const)(
			"reports a current $0 failure",
			async (command) => {
				await host.openRepository();
				const read = host.holdNextReply(command);
				await host.selectCommit("first");
				await read.entered;

				read.reject({ code: "git_error", message: "commit data unavailable" });
				await repliesShown();

				expect(toasts.items).toContainEqual(
					expect.objectContaining({
						kind: "error",
						message: "commit data unavailable",
					}),
				);
				expect(screen.queryByTestId("commit-detail")).toBeNull();
			},
		);

		it("ignores an obsolete metadata failure after a newer commit is usable", async () => {
			await host.openRepository();
			const read = host.holdNextReply("get_commit_detail");
			await host.selectCommit("first");
			await read.entered;
			await host.selectCommit("second");
			await screen.findByText("second.txt");

			read.reject({
				code: "git_error",
				message: "old commit data unavailable",
			});
			await repliesShown();

			expect(toasts.items).toEqual([]);
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"second change",
			);
		});

		it("retains usable files and details after statistics fail", async () => {
			const statistics = host.holdNextReply("commit_stat");
			await host.openRepository();
			await host.selectCommit("first");
			await screen.findByText("first.txt");

			statistics.reject({
				code: "git_error",
				message: "statistics unavailable",
			});
			await repliesShown();

			expect(screen.getByText("first.txt")).toBeVisible();
			expect(screen.getByTestId("commit-detail")).toHaveTextContent(
				"first change",
			);
			expect(toasts.items).toEqual([]);
		});

		it("does not resurrect failed details when statistics arrive later", async () => {
			const files = host.holdNextReply("list_commit_files");
			const statistics = host.holdNextReply("commit_stat");
			await host.openRepository();
			await host.selectCommit("first");
			await files.entered;
			await statistics.entered;

			files.reject({ code: "git_error", message: "file list unavailable" });
			await repliesShown();
			statistics.release({ files_changed: 1, insertions: 17, deletions: 2 });
			await repliesShown();

			expect(screen.queryByTestId("commit-detail")).toBeNull();
			expect(screen.queryByText("first.txt")).toBeNull();
		});
	});
});

async function startSearch(query: string): Promise<void> {
	await host.emit("search-toggle", null);
	const search = await screen.findByPlaceholderText("Search commits…");
	vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
	await fireEvent.input(search, { target: { value: query } });
	await vi.advanceTimersByTimeAsync(200);
	vi.useRealTimers();
}

function recordGraphScrolls(container: HTMLElement): number[] {
	const viewport = container.querySelector<HTMLElement>(
		".virtual-list-viewport",
	);
	if (!viewport) throw new Error("commit graph viewport is not shown");

	const scrolls: number[] = [];
	viewport.scrollTo = (options?: ScrollToOptions | number) => {
		if (typeof options !== "number") scrolls.push(options?.top ?? 0);
	};

	return scrolls;
}

/** Every status the page comes to show from here on, in the order shown. */
function recordStatuses(): string[] {
	const said: string[] = [];
	const observer = new MutationObserver(() => {
		for (const status of screen.queryAllByRole("status")) {
			const text = status.textContent?.trim() ?? "";
			if (said.at(-1) !== text) said.push(text);
		}
	});
	observer.observe(document.body, { subtree: true, childList: true });
	onTestFinished(() => observer.disconnect());

	return said;
}

async function pressNavigationKey(key: string): Promise<void> {
	const graph = commitRow("first").closest('[role="listbox"]');
	if (!graph) throw new Error("commit graph is not shown");

	await fireEvent.keyDown(graph, { key });
}

function* ancestorsOf(node: HTMLElement): Generator<HTMLElement> {
	for (let at = node.parentElement; at; at = at.parentElement) yield at;
}
