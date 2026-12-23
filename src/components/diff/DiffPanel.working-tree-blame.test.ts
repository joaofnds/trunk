import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import DiffPanel from "../../__tests__/helpers/controlled-diff-panel.svelte";
import {
	answerBlame,
	answerUncommitted,
	BLAME,
	CREDIT,
	creditedChangeProps,
	creditedCommitProps,
	mountAtHead,
	mountReactive,
	NEXT_HEAD,
	RUN,
	renderCreditedChanges,
	SHOWN_LINES,
	sidesRead,
} from "../../__tests__/helpers/credited-diff.js";
import { creditsReply } from "../../__tests__/helpers/credits-reply.js";
import { testDiff } from "../../__tests__/helpers/diff-panel-files.js";
import { diffPanelHost } from "../../__tests__/helpers/diff-panel-host.js";
import type { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import { flushPrefs, showDiff } from "../../__tests__/helpers/shown-diff.js";
import { toastsShown } from "../../__tests__/helpers/shown-toasts.js";
import {
	drawTextAt,
	forgetTextBoxes,
} from "../../__tests__/helpers/text-layout.js";
import type { FileDiff } from "../../lib/command-replies.js";

let host: RepositoryReadHost;

beforeEach(() => {
	host = diffPanelHost();
});

describe("DiffPanel blame of the working tree", () => {
	beforeEach(() => {
		answerBlame(host, "Ana Lima");
		drawTextAt([]);
	});

	afterEach(() => {
		forgetTextBoxes();
	});

	it.each(["staged", "unstaged"] as const)(
		"lets the keys move the credit through the code of the %s diff",
		(diffKind) => {
			renderCreditedChanges(diffKind);

			expect(screen.getByRole("textbox", { name: "Code" })).toBeInTheDocument();
		},
	);

	describe("in a file shown whole", () => {
		const WHOLE: FileDiff = {
			...testDiff,
			hunks: [
				{
					header: "@@ -1,3 +1,3 @@",
					fingerprint: "whole",
					old_start: 1,
					old_lines: 3,
					new_start: 1,
					new_lines: 3,
					lines: [
						"import { foo } from 'bar';",
						"const x = 2;",
						"export { x };",
					].map((content, index) => ({
						origin: "Context",
						content,
						old_lineno: index + 1,
						new_lineno: index + 1,
						spans: [],
						pairing: { kind: "unknown" },
					})),
				},
			],
		};
		/** The working tree's change to the file, which adds its first line. */
		const ADDS_TOP: FileDiff = {
			...WHOLE,
			hunks: [
				{
					header: "@@ -0,0 +1 @@",
					fingerprint: "top",
					old_start: 0,
					old_lines: 0,
					new_start: 1,
					new_lines: 1,
					lines: [
						{
							origin: "Add",
							content: "import { foo } from 'bar';",
							old_lineno: null,
							new_lineno: 1,
							spans: [],
							pairing: { kind: "unknown" },
						},
					],
				},
			],
		};

		/** Has git answer what the working tree changes in the file with
		 *  `unstaged`, or with no change where it is null, and the backend
		 *  credit each line to Ana Lima, save the first line where the working
		 *  tree adds it, which the unstaged change wrote. */
		function answerWhole(unstaged: FileDiff | null) {
			const changes = unstaged === null ? [] : [unstaged];
			host.seedResponse("diff_unstaged", changes);
			host.answers("line_credits", (args) =>
				wholeReply(args, unstaged !== null),
			);
		}

		function wholeReply(
			args: Record<string, unknown> | undefined,
			addsTop: boolean,
		) {
			const first = Number(args?.first);
			const last = Number(args?.last);
			const reply = creditsReply(args, "Ana Lima");
			if (!addsTop || first > 1) return reply;

			const [run] = reply.runs;
			const rest =
				last > 1 ? [{ ...run, line: 2, count: last - 1, source_line: 8 }] : [];
			return {
				...reply,
				runs: [
					{ line: 1, count: 1, kind: "uncommitted", change: "unstaged" },
					...rest,
				],
			};
		}

		function wholeProps(): ComponentProps<typeof DiffPanel> {
			return creditedCommitProps({
				fileDiffs: [WHOLE],
				commitDetail: null,
				diffKind: "current_file",
			});
		}

		/** Mounts the file shown whole, where setting `refreshToken` on what it
		 *  returns signals that prop alone, as a write to the repository does. */
		function mountWhole() {
			return mountReactive({ ...wholeProps(), refreshToken: 0 });
		}

		it("credits a line to the commit that wrote it", async () => {
			answerWhole(null);
			await showDiff(wholeProps());

			await fireEvent.click(screen.getByText("const x = 2;"));

			expect(
				await screen.findByRole("button", { name: CREDIT }),
			).toBeInTheDocument();
		});

		it("names a line the working tree added by the unstaged change", async () => {
			answerWhole(ADDS_TOP);
			await showDiff(wholeProps());

			await fireEvent.click(screen.getByText("import { foo } from 'bar';"));

			expect(await screen.findByText("Unstaged")).toBeInTheDocument();
		});

		it("asks for the line as the working tree shows it", async () => {
			answerWhole(null);
			await showDiff(wholeProps());

			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });

			expect(sidesRead(host)).toEqual([{ type: "workingTree" }]);
		});

		it("reads the reader's line afresh once what the working tree changes moves", async () => {
			answerWhole(null);
			const props = mountWhole();
			await flushPrefs();
			await fireEvent.click(
				await screen.findByText("import { foo } from 'bar';"),
			);
			await screen.findByRole("button", { name: CREDIT });
			answerWhole(ADDS_TOP);

			props.refreshToken = 1;

			expect(await screen.findByText("Unstaged")).toBeInTheDocument();
		});

		it("reads the lines of the blame column again once what the working tree changes moves", async () => {
			answerWhole(null);
			const props = mountWhole();
			await fireEvent.click(await screen.findByRole("button", { name: BLAME }));
			await waitFor(() =>
				expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(3),
			);
			answerWhole(ADDS_TOP);

			props.refreshToken = 1;

			await waitFor(() =>
				expect(screen.getAllByRole("button", { name: RUN })).toHaveLength(2),
			);
		});

		it("leaves the credit as read when a refresh finds the same change", async () => {
			answerWhole(null);
			const props = mountWhole();
			await flushPrefs();
			await fireEvent.click(await screen.findByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			const before = host.count("line_credits");

			props.refreshToken = 1;
			await waitFor(() => expect(host.count("diff_unstaged")).toBe(2));
			await flushPrefs();

			expect(host.count("line_credits")).toBe(before);
		});

		it("reads the change once while a parent hands down the same props", async () => {
			answerWhole(null);
			const props = wholeProps();
			const { rerender } = render(DiffPanel, { props });
			await flushPrefs();

			await rerender(props);
			await flushPrefs();

			expect(host.count("diff_unstaged")).toBe(1);
		});

		it("keeps a newer read of the change over an older one that lands late", async () => {
			const older = host.holdNextReply("diff_unstaged");
			host.answers("line_credits", (args) => creditsReply(args, "Ana Lima"));
			const props = mountWhole();
			await flushPrefs();
			props.refreshToken = 1;
			await fireEvent.click(
				await screen.findByText("import { foo } from 'bar';"),
			);
			await screen.findByRole("button", { name: CREDIT });

			older.release([ADDS_TOP]);
			await flushPrefs();

			expect(screen.getByRole("button", { name: CREDIT })).toBeInTheDocument();
		});

		it("says why when what the working tree changes cannot be read", async () => {
			host.refuses("diff_unstaged", {
				code: "git_error",
				message: "index locked",
			});

			render(DiffPanel, { props: wholeProps() });

			await waitFor(() =>
				expect(toastsShown()).toEqual([
					{ message: "index locked", kind: "error" },
				]),
			);
		});

		it("says nothing of an older read that fails after a newer one", async () => {
			const older = host.holdNextReply("diff_unstaged");
			const props = mountWhole();
			await flushPrefs();
			props.refreshToken = 1;
			await flushPrefs();

			older.reject({ code: "git_error", message: "index locked" });
			await flushPrefs();

			expect(toastsShown()).toEqual([]);
		});

		it("lets the keys move the credit through its code", () => {
			answerWhole(null);
			render(DiffPanel, { props: wholeProps() });

			expect(screen.getByRole("textbox", { name: "Code" })).toBeInTheDocument();
		});
	});

	describe("in the staged diff", () => {
		it("names a line the staged change wrote", async () => {
			answerUncommitted(host);
			renderCreditedChanges("staged");

			await fireEvent.click(screen.getByText("const x = 2;"));

			expect(await screen.findByText("Staged")).toBeInTheDocument();
		});

		it("opens the blame column from the toolbar", async () => {
			renderCreditedChanges("staged");

			await fireEvent.click(screen.getByRole("button", { name: BLAME }));

			expect(await screen.findAllByRole("button", { name: RUN })).toHaveLength(
				SHOWN_LINES,
			);
		});

		it("reads the reader's line afresh once HEAD moves", async () => {
			const props = mountAtHead(creditedChangeProps("staged"));
			await fireEvent.click(await screen.findByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			answerBlame(host, "Bo Chen");

			props.headCommit = NEXT_HEAD;

			expect(
				await screen.findByRole("button", {
					name: /^Show where this line last changed\. Bo Chen/,
				}),
			).toBeInTheDocument();
		});

		it("reads the reader's line afresh once the diff reloads", async () => {
			const { rerender } = renderCreditedChanges("staged");
			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });
			answerBlame(host, "Bo Chen");

			await rerender({ fileDiffs: [{ ...testDiff }] });
			await fireEvent.click(screen.getByText("const x = 2;"));

			expect(
				await screen.findByRole("button", {
					name: /^Show where this line last changed\. Bo Chen/,
				}),
			).toBeInTheDocument();
		});
	});

	describe("in the unstaged diff", () => {
		it("names a line the unstaged change wrote", async () => {
			answerUncommitted(host, "unstaged");
			renderCreditedChanges("unstaged");

			await fireEvent.click(screen.getByText("const x = 2;"));

			expect(await screen.findByText("Unstaged")).toBeInTheDocument();
		});

		it("asks for a line of the working tree as the working tree shows it", async () => {
			renderCreditedChanges("unstaged");

			await fireEvent.click(screen.getByText("const x = 2;"));
			await screen.findByRole("button", { name: CREDIT });

			expect(sidesRead(host)).toEqual([
				{ type: "workingTree" },
				{ type: "index" },
			]);
		});

		it("reads the reader's line afresh once a commit moves HEAD", async () => {
			answerUncommitted(host);
			const props = mountAtHead(creditedChangeProps("unstaged"));
			await fireEvent.click(
				await screen.findByText("import { foo } from 'bar';"),
			);
			await screen.findByText("Staged");
			answerBlame(host, "Ana Lima");

			props.headCommit = NEXT_HEAD;

			expect(
				await screen.findByRole("button", { name: CREDIT }),
			).toBeInTheDocument();
		});

		it("reads the lines of the blame column again once a commit moves HEAD", async () => {
			const props = mountAtHead(creditedChangeProps("unstaged"));
			await fireEvent.click(await screen.findByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });
			answerBlame(host, "Bo Chen");

			props.headCommit = NEXT_HEAD;

			expect(
				await screen.findAllByRole("button", {
					name: /^Show where these lines last changed\. Bo Chen/,
				}),
			).toHaveLength(SHOWN_LINES);
		});

		it("reads the lines of the blame column again once the diff reloads", async () => {
			const { rerender } = renderCreditedChanges("unstaged");
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });
			answerBlame(host, "Bo Chen");

			await rerender({ fileDiffs: [{ ...testDiff }] });

			expect(
				await screen.findAllByRole("button", {
					name: /^Show where these lines last changed\. Bo Chen/,
				}),
			).toHaveLength(SHOWN_LINES);
		});

		it("closes the blame column once the reloaded diff no longer shows its file", async () => {
			const { rerender } = renderCreditedChanges("unstaged");
			await fireEvent.click(screen.getByRole("button", { name: BLAME }));
			await screen.findAllByRole("button", { name: RUN });

			await rerender({
				fileDiffs: [{ ...testDiff, path: "src/other.ts" }],
			});

			expect(screen.getByRole("button", { name: BLAME })).toHaveAttribute(
				"aria-pressed",
				"false",
			);
		});
	});
});
