import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { creditsReply } from "../../__tests__/helpers/credits-reply.js";
import {
	chooseBlameOption,
	detectionsRead,
	openBlameOptions,
	REFUSAL,
	refuseIgnoreList,
} from "../../__tests__/helpers/diff/blame-options.js";
import { comparePair } from "../../__tests__/helpers/diff/compare-pair.js";
import DiffPanel from "../../__tests__/helpers/diff/controlled-diff-panel.svelte";
import {
	answerBlame,
	answerUncommitted,
	BLAME,
	CREDIT,
	creditedChangeProps,
	creditedCommitProps,
	mountOverTree,
	RUN,
	renderCreditedCommit,
	SHOWN_LINES,
	sidesRead,
} from "../../__tests__/helpers/diff/credited-diff.js";
import {
	authorsByRow,
	openCreditsBetweenHalves,
} from "../../__tests__/helpers/diff/credits-between-halves.js";
import { diffHistory } from "../../__tests__/helpers/diff/diff-history.js";
import {
	nonMergeCommit,
	testDiff,
} from "../../__tests__/helpers/diff/diff-panel-files.js";
import {
	diffPanelHost,
	menuOffers,
	openMore,
} from "../../__tests__/helpers/diff/diff-panel-host.js";
import { HEAD } from "../../__tests__/helpers/diff/fake-working-tree.svelte.js";
import { showDiff } from "../../__tests__/helpers/diff/shown-diff.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { drawTextAt } from "../../__tests__/helpers/text-layout.js";
import type { CommitDetail, FileDiff } from "../../lib/command-replies.js";
import { DiffPreferences } from "../../lib/diff/diff-preferences.svelte.js";
import { displayPath } from "../../lib/files/file-status.js";
import type { FileAtCommit } from "../../lib/history/file-history.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe(DiffPanel, () => {
	it("has no more lines credited once it is closed", async () => {
		const first = host.holdNextReply("line_credits");
		const panel = renderCreditedCommit();
		await first.entered;

		panel.unmount();
		first.release({ status: "refused", reason: "tooLarge" });
		await repliesShown();

		expect(host.count("line_credits")).toBe(1);
	});

	it("is off over rendered Markdown, whose blocks have no lines to credit", async () => {
		answerBlame(host, "Ana Lima");
		host.seedResponse("render_markdown_diff", {
			rows: [],
			whitespaceOnly: false,
			changedLines: [],
		});
		renderCreditedCommit({ file: { ...testDiff, path: "README.md" } });
		await openBlameOptions(host);

		await press("Show rendered markdown");

		const blame = screen.getByRole("button", { name: BLAME });
		expect(blame).toBeDisabled();
		expect(blame).toHaveAccessibleDescription(
			"Show the source to see who last changed each line",
		);
		await openMore(host);
		expect(host.contextMenu.offers("Blame Options")).toBe(false);
	});

	describe("blame of a commit", () => {
		beforeEach(() => answerBlame(host, "Ana Lima"));

		const BEFORE = "Show the file before this change";

		describe("of a review snapshot", () => {
			const SNAPSHOT = "5a95000000000000000000000000000000000000";
			const snapshotDetail: CommitDetail = { ...nonMergeCommit, oid: SNAPSHOT };

			it("asks for the snapshot's lines as its commit, which the backend knows as a snapshot", async () => {
				renderCreditedCommit({ commitDetail: snapshotDetail });

				await fireEvent.click(screen.getByText("const x = 2;"));
				await screen.findByRole("button", { name: CREDIT });

				expect(sidesRead(host)).toEqual([
					{ type: "commit", oid: SNAPSHOT },
					{ type: "commit", oid: nonMergeCommit.parent_oids[0] },
				]);
			});

			it("names the runs a review kept in the blame column", async () => {
				answerUncommitted(host, "snapshot");
				renderCreditedCommit({ commitDetail: snapshotDetail });

				await fireEvent.click(screen.getByRole("button", { name: BLAME }));

				const [name] = await screen.findAllByText("Kept by a review");
				expect(name.parentElement).toHaveTextContent(/^Kept by a review$/);
			});
		});

		describe("of a stash", () => {
			const SAVED_TREE = "57a5000000000000000000000000000000000000";
			const SAVED_INDEX = "1de5000000000000000000000000000000000000";
			const stashDetail: CommitDetail = {
				...nonMergeCommit,
				oid: SAVED_TREE,
				parent_oids: [...nonMergeCommit.parent_oids, SAVED_INDEX],
				is_stash: true,
			};

			it("offers neither a line's credit nor the blame column", async () => {
				answerUncommitted(host, "stashed");
				renderCreditedCommit({ commitDetail: stashDetail });
				const before = host.count("line_credits");

				await fireEvent.click(screen.getByText("const x = 2;"));
				await repliesShown();

				expect(host.count("line_credits")).toBe(before);
				expect(screen.queryByRole("button", { name: BLAME })).toBeNull();
			});

			it("credits a line the stash saved where it is compared", async () => {
				answerUncommitted(host, "stashed");
				renderCreditedCommit({
					commitDetail: stashDetail,
					comparison: comparePair({
						baseOid: HEAD,
						targetOid: stashDetail.oid,
					}),
				});

				await fireEvent.click(screen.getByText("const x = 2;"));

				expect(await screen.findByText("Stashed")).toBeVisible();
			});
		});

		describe("where no line of the file can be credited", () => {
			beforeEach(() => {
				host.seedResponse("line_credits", {
					status: "refused",
					reason: "filterDriver",
				});
			});

			it("says why in place of the line's credit", async () => {
				renderCreditedCommit();

				await fireEvent.click(screen.getByText("const x = 2;"));

				expect(await screen.findByText("Filtered file")).toBeVisible();
			});

			it("tells a screen reader why", async () => {
				renderCreditedCommit();

				await fireEvent.click(screen.getByText("const x = 2;"));

				const news = await screen.findByText(
					"After, line 2. Git runs this file through a filter driver, such as Git LFS, that Trunk cannot run.",
				);
				expect(news.closest("[aria-live=polite]")).not.toBeNull();
			});
		});

		it("asks for the line with the diff's whitespace setting", async () => {
			const preferences = new DiffPreferences();
			preferences.ignoreWhitespace.choose(true);
			renderCreditedCommit({ diffPreferences: preferences });

			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });

			expect(
				host
					.sent("line_credits")
					.map(({ ignoreWhitespace }) => ignoreWhitespace),
			).toEqual([true, true]);
		});

		it("asks nothing of the working tree to credit a commit's lines", async () => {
			await showDiff(creditedCommitProps());

			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });

			expect(host.count("diff_unstaged")).toBe(0);
		});

		it("shows the change its credit names, at the line, on the first press", async () => {
			const opened: [string, string, number][] = [];
			renderCreditedCommit({
				history: diffHistory({
					showLastChange: (author) =>
						opened.push([
							author.commit,
							displayPath(author.sourcePath),
							author.sourceLine,
						]),
				}),
			});
			await fireEvent.click(screen.getByText("const x = 2;"));

			await fireEvent.click(
				await screen.findByRole("button", { name: CREDIT }),
			);

			expect(opened).toEqual([["5eed", "src/old-main.ts", 8]]);
			expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
		});

		it("shows the change a run of the column names", async () => {
			const opened: string[] = [];
			renderCreditedCommit({
				history: diffHistory({
					showLastChange: (author) => opened.push(author.commit),
				}),
			});
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			const [run] = await screen.findAllByRole("button", { name: RUN });
			await fireEvent.click(run);

			expect(opened).toEqual(["5eed"]);
		});

		it("opens the blame column from the toolbar", async () => {
			renderCreditedCommit();

			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			await screen.findAllByRole("button", { name: RUN });
			expect(await screen.findAllByRole("button", { name: RUN })).toHaveLength(
				SHOWN_LINES,
			);
			expect(screen.getByRole("button", { name: BLAME })).toHaveAttribute(
				"aria-pressed",
				"true",
			);
		});

		it("closes the blame column from the toolbar", async () => {
			renderCreditedCommit();
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
		});

		it("closes the blame column on Escape once the reader's line is put away", async () => {
			renderCreditedCommit();
			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			await fireEvent.keyDown(document.body, { key: "Escape" });
			await fireEvent.keyDown(document.body, { key: "Escape" });

			expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]);
		});

		it("keeps the blame column while Escape puts the reader's line away", async () => {
			renderCreditedCommit();
			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			await fireEvent.keyDown(document.body, { key: "Escape" });

			expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(
				SHOWN_LINES,
			);
		});

		it("shows the blame column with the line credit off", async () => {
			const diffPreferences = new DiffPreferences();
			diffPreferences.lineCredit.choose(false);
			renderCreditedCommit({ diffPreferences });

			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			expect(await screen.findAllByRole("button", { name: RUN })).toHaveLength(
				SHOWN_LINES,
			);
		});

		it("keeps the blame column open when the line credit is turned off", async () => {
			const diffPreferences = new DiffPreferences();
			renderCreditedCommit({ diffPreferences });
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			diffPreferences.lineCredit.choose(false);
			await tick();

			expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(
				SHOWN_LINES,
			);
		});

		it("offers to try again when it cannot read who changed the lines", async () => {
			host.refuses("line_credits", {
				code: "git_error",
				message: "git is missing",
			});
			renderCreditedCommit();

			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			expect(
				await screen.findByRole("button", {
					name: "Could not read who last changed these lines: git is missing. Retry.",
				}),
			).toBeInTheDocument();
		});

		describe("where git refuses an ignore list", () => {
			beforeEach(() => {
				host.answers("line_credits", (args) => refuseIgnoreList(args));
			});

			it("offers the column a blame without ignore lists", async () => {
				renderCreditedCommit();

				await fireEvent.click(screen.getByRole("button", { name: BLAME }));

				expect(
					await screen.findByRole("button", {
						name: `Could not read who last changed these lines: ${REFUSAL}. Blame without ignore lists.`,
					}),
				).toBeInTheDocument();
			});

			it("offers the reader's line a blame without ignore lists", async () => {
				renderCreditedCommit();

				await fireEvent.click(screen.getByText("const x = 2;"));

				expect(
					await screen.findByRole("button", {
						name: `Could not read who last changed this line: ${REFUSAL}. Blame without ignore lists.`,
					}),
				).toBeInTheDocument();
			});

			it("blames without ignore lists once the reader takes the offer", async () => {
				renderCreditedCommit();
				await fireEvent.click(screen.getByRole("button", { name: BLAME }));

				await fireEvent.click(
					await screen.findByRole("button", {
						name: /Blame without ignore lists\.$/,
					}),
				);

				expect(
					await screen.findAllByRole("button", { name: RUN }),
				).toHaveLength(SHOWN_LINES);
			});

			it("credits the reader's line without ignore lists once the reader takes the offer", async () => {
				renderCreditedCommit();
				await fireEvent.click(screen.getByText("const x = 2;"));

				await fireEvent.click(
					await screen.findByRole("button", {
						name: /Blame without ignore lists\.$/,
					}),
				);

				expect(
					await screen.findByRole("button", { name: CREDIT }),
				).toBeInTheDocument();
			});
		});

		describe("blame options", () => {
			beforeEach(() => {
				host.answers("line_credits", (args) => creditsReply(args, "Ana Lima"));
			});

			it("are offered in More with the blame column closed", async () => {
				renderCreditedCommit();

				await openMore(host);

				await menuOffers(host, "Blame Options");
				expect(screen.getByRole("button", { name: BLAME })).toHaveAttribute(
					"aria-pressed",
					"false",
				);
			});

			it("look past whitespace once the reader turns that on", async () => {
				renderCreditedCommit();
				await openBlameOptions(host);

				await chooseBlameOption(host, "Ignore Whitespace");

				await waitFor(() =>
					expect(detectionsRead(host)).toContainEqual({
						ignoreWhitespace: true,
						moves: false,
						copies: false,
					}),
				);
			});
		});

		it("keeps the blame column once the diff shows another file", async () => {
			const other: FileDiff = { ...testDiff, path: "src/other.ts" };
			const { rerender } = renderCreditedCommit({ file: testDiff });
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			await rerender({ file: other });

			expect(screen.getByRole("button", { name: BLAME })).toHaveAttribute(
				"aria-pressed",
				"true",
			);
			expect(await screen.findAllByRole("button", { name: RUN })).not.toEqual(
				[],
			);
		});

		it("opens and closes the blame column with another diff's", async () => {
			const preferences = new DiffPreferences();
			renderCreditedCommit({ diffPreferences: preferences });

			preferences.setBlameColumn(true);
			const opened = await screen.findAllByRole("button", { name: RUN });
			preferences.setBlameColumn(false);

			expect(opened).not.toEqual([]);
			await waitFor(() =>
				expect(screen.queryAllByRole("button", { name: RUN })).toEqual([]),
			);
		});

		it("reads the blame of a file once as it opens under a column left on", async () => {
			const preferences = new DiffPreferences();
			preferences.setBlameColumn(true);

			renderCreditedCommit({ diffPreferences: preferences });
			await screen.findAllByRole("button", { name: RUN });

			const reads = host
				.sent("line_credits")
				.map((args) => JSON.stringify(args));
			expect(reads).toEqual(Array.from(new Set(reads)));
		});

		describe("the blame column of the split layout", () => {
			const BETWEEN = [
				["Ana Lima"],
				["Bo Chen", "Ana Lima"],
				["Ana Lima"],
				["Ana Lima"],
			];

			it("names one author beside an unchanged line, and the old then the new beside a changed one", async () => {
				await openCreditsBetweenHalves(host);

				expect(authorsByRow()).toEqual(BETWEEN);
			});

			it("stays as it is when the reader clicks a line of the other half", async () => {
				await openCreditsBetweenHalves(host);

				await fireEvent.click(screen.getByText("const x = 1;"));

				expect(authorsByRow()).toEqual(BETWEEN);
			});

			it("stays as it is when Left crosses to the other half", async () => {
				await openCreditsBetweenHalves(host);

				await fireEvent.keyDown(screen.getByRole("textbox", { name: "Code" }), {
					key: "ArrowLeft",
				});

				expect(authorsByRow()).toEqual(BETWEEN);
			});
		});

		it("shows the file before the change its credit names", async () => {
			const shown: (FileAtCommit | null)[] = [];
			renderCreditedCommit({
				history: diffHistory({
					showBeforeChange: (author) => shown.push(author.before),
				}),
			});

			await fireEvent.click(screen.getByText("const x = 2;"));
			await fireEvent.click(
				await screen.findByRole("button", { name: BEFORE }),
			);

			expect(shown).toEqual([{ commit: "fade", path: "src/main.ts" }]);
		});

		it("shows the file before the change a run of the blame column names", async () => {
			const shown: (FileAtCommit | null)[] = [];
			renderCreditedCommit({
				history: diffHistory({
					showBeforeChange: (author) => shown.push(author.before),
				}),
			});
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			const runs = await screen.findAllByRole("button", { name: RUN });
			await fireEvent.contextMenu(runs[0]);
			await menuOffers(host, "Show File Before This Change");
			host.contextMenu.choose("Show File Before This Change");

			expect(shown).toEqual([{ commit: "fade", path: "src/main.ts" }]);
		});

		it("leaves the credit of a commit as read when HEAD moves", async () => {
			const tree = mountOverTree(creditedCommitProps());
			await fireEvent.click(await screen.findByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			const before = host.count("line_credits");

			tree.commit();
			await repliesShown();

			expect(host.count("line_credits")).toBe(before);
		});

		it("credits the first line the pointer moves onto from what it read as the diff opened", async () => {
			renderCreditedCommit();
			await waitFor(() => expect(host.count("line_credits")).toBe(2));
			await tick();

			await fireEvent.mouseMove(screen.getByText("const x = 2;"), {
				clientX: 1,
			});

			expect(screen.getByRole("button", { name: CREDIT })).toBeInTheDocument();
			expect(host.count("line_credits")).toBe(2);
		});

		it("reads who wrote the file's lines again as its diff reloads", async () => {
			const { rerender } = render(DiffPanel, {
				props: creditedChangeProps("unstaged"),
				context: clockContext(),
			});
			await waitFor(() => expect(host.count("line_credits")).toBe(2));

			await rerender({ file: { ...testDiff } });

			await waitFor(() => expect(host.count("line_credits")).toBe(4));
		});

		it("opens the blame column on what it read as the diff opened", async () => {
			renderCreditedCommit();
			await waitFor(() => expect(host.count("line_credits")).toBe(2));

			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			expect(host.count("line_credits")).toBe(2);
		});

		it("reads no line once the line credit is turned off", async () => {
			const diffPreferences = new DiffPreferences();
			renderCreditedCommit({ diffPreferences });
			const before = host.count("line_credits");

			diffPreferences.lineCredit.choose(false);
			await tick();
			await fireEvent.click(screen.getByText("const x = 2;"));
			await repliesShown();

			expect(host.count("line_credits")).toBe(before);
		});

		it("puts the credit away on Escape", async () => {
			renderCreditedCommit();
			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });

			await fireEvent.keyDown(document.body, { key: "Escape" });

			expect(screen.queryByRole("button", { name: CREDIT })).toBeNull();
		});

		it("tells a screen reader who last changed the clicked line", async () => {
			renderCreditedCommit();

			await fireEvent.click(screen.getByText("const x = 2;"));

			const news = await screen.findByText(
				/^After, line 2, last changed by Ana Lima, /,
			);
			expect(news.closest("[aria-live=polite]")).not.toBeNull();
		});

		it("tells a screen reader when it cannot read who changed the line", async () => {
			host.refuses("line_credits", {
				code: "git_error",
				message: "git is missing",
			});
			renderCreditedCommit();

			await fireEvent.click(screen.getByText("const x = 2;"));

			const news = await screen.findByText(
				"After, line 2, could not read who last changed it: git is missing",
			);
			expect(news.closest("[aria-live=polite]")).not.toBeNull();
		});

		it("names no line in the toolbar where the code leaves the row no room", async () => {
			drawTextAt([{ left: 0, right: 900, top: 0, bottom: 400 }]);
			renderCreditedCommit();

			await fireEvent.click(screen.getByText("const x = 2;"));

			const news = await screen.findByText(
				/^After, line 2, last changed by Ana Lima, /,
			);
			expect(news.closest("[aria-live=polite]")).not.toBeNull();
			expect(screen.queryByText("After · line 2")).toBeNull();
			expect(screen.queryByRole("button", { name: CREDIT })).toBeNull();
		});

		it("lets the keys move the credit through a commit's code", () => {
			renderCreditedCommit();

			expect(screen.getByRole("textbox", { name: "Code" })).toBeInTheDocument();
		});
	});
});
