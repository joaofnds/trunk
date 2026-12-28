import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aConflict, makeFile } from "../../__tests__/helpers/factories.js";
import { aRebase } from "../../__tests__/helpers/operations.js";
import { aStopOf, LANDED } from "../../__tests__/helpers/outcomes.js";
import { press } from "../../__tests__/helpers/press-button.js";
import {
	errorsShown,
	toastsShown,
} from "../../__tests__/helpers/shown-toasts.js";
import { operationBanner } from "../../__tests__/helpers/staging/shown-operation-banner.js";
import { StagingHost } from "../../__tests__/helpers/staging/staging-host.js";
import {
	buttonStates,
	filesIn,
	filesListed,
} from "../../__tests__/helpers/staging/staging-panel.js";
import type { CommandName } from "../../lib/invoke.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
});

describe(StagingPanel, () => {
	describe("while a rebase is stopped at a commit", () => {
		beforeEach(() => {
			host.stops(aRebase({ message: "reword the parser" }));
		});

		it.each(["feature", "main"])(
			"copies %s when its branch chip is pressed",
			async (name) => {
				await host.open();

				await press(name);

				expect(host.clipboard.text).toBe(name);
			},
		);

		it("copies the full SHA it rebases onto when no branch points there", async () => {
			const onto = "7d6008b2c4e1f0a9b8c7d6e5f4a3b2c1d0e9f8a7";
			host.stops(aRebase({ onto: { commit: onto, branch: null } }));
			await host.open();

			await press("7d6008b");

			expect(host.clipboard.text).toBe(onto);
		});

		it("warns until every conflict is resolved", async () => {
			host.holds({ conflicted: [aConflict("src/a.ts")] });
			await host.open();
			expect(operationBanner()).toHaveClass("bg-banner-warning-bg");

			host.holds({ conflicted: [] });
			await host.reportChange();

			expect(operationBanner()).toHaveClass("bg-banner-info-bg");
		});

		it("lists the user's own edits beside the resolved files", async () => {
			host.holds({
				staged: [makeFile("src/a.ts")],
				unstaged: [makeFile("notes.md")],
			});

			await host.open();

			expect(filesIn("staged")).toEqual(["src/a.ts"]);
			expect(filesIn("unstaged")).toEqual(["notes.md"]);
		});

		it("hides an empty unstaged list", async () => {
			host.holds({ staged: [makeFile("src/a.ts")] });

			await host.open();

			expect(filesListed()).toEqual(["src/a.ts"]);
			expect(screen.queryByTestId("staging-unstaged-section")).toBeNull();
		});

		it("shows the commit's message in the text font", async () => {
			await host.open();

			const summary = screen.getByRole("textbox", { name: "Summary" });

			expect(summary).toHaveValue("reword the parser");
			expect(summary).toHaveClass("font-prose");
		});

		it("shows every line of the commit's message", async () => {
			host.stops(
				aRebase({ message: "#12 reword the parser\n\n# Why\nit is slow" }),
			);

			await host.open();

			expect(screen.getByRole("textbox", { name: "Summary" })).toHaveValue(
				"#12 reword the parser",
			);
			expect(screen.getByRole("textbox", { name: "Description" })).toHaveValue(
				"# Why\nit is slow",
			);
		});

		it("keeps what the user typed when a change leaves the rebase at the same commit", async () => {
			await host.open();
			const summary = screen.getByRole("textbox", { name: "Summary" });
			await fireEvent.input(summary, { target: { value: "reword the lexer" } });

			await host.reportChange();

			expect(host.count("get_operation_state")).toBe(2);
			expect(summary).toHaveValue("reword the lexer");
		});

		it("reports a continue git refused in git's own words, even when they name a conflict", async () => {
			const refusal =
				"Your local changes to the following files would be overwritten by merge:\n\tsrc/conflict.rs";
			host.refuses("rebase_continue", {
				code: "rebase_error",
				message: `error: ${refusal}`,
			});
			await host.open();

			await press("Continue Rebase");

			expect(errorsShown()).toEqual([
				`Could not continue the rebase:\n${refusal}`,
			]);
		});

		it("says the rebase completed once a continue lands the last commit", async () => {
			host.seedResponse("rebase_continue", LANDED);
			await host.open();

			await press("Continue Rebase");

			expect(toastsShown()).toEqual([
				{ message: "Rebase completed", kind: "success" },
			]);
		});

		it("says nothing when a continue stops at the next commit, which the panel shows", async () => {
			host.seedResponse("rebase_continue", aStopOf("rebase"));
			await host.open();

			await press("Continue Rebase");

			expect(toastsShown()).toEqual([]);
		});

		it("names the commit a skip drops under the pointer", async () => {
			await host.open();

			expect(screen.getByRole("button", { name: "Skip" })).toHaveAttribute(
				"data-tooltip",
				'Drop "reword the parser" and go on with the rest',
			);
		});

		it("names the commit it skipped when git stops at the next one", async () => {
			host.seedResponse("rebase_skip", aStopOf("rebase"));
			await host.open();

			await press("Skip");

			expect(toastsShown()).toEqual([
				{ message: 'Skipped "reword the parser"', kind: "success" },
			]);
		});

		it("names the commit the rebase completed without", async () => {
			host.seedResponse("rebase_skip", LANDED);
			await host.open();

			await press("Skip");

			expect(toastsShown()).toEqual([
				{
					message: 'Rebase completed without "reword the parser"',
					kind: "success",
				},
			]);
		});

		it("asks before a skip discards edits outside the commit", async () => {
			host.holds({
				conflicted: [aConflict("src/a.ts")],
				unstaged: [makeFile("notes.md")],
			});
			await host.open();

			await press("Skip");

			expect(host.dialog.questions).toEqual([
				'Skip "reword the parser"? This will also discard your unstaged changes. This cannot be undone.',
			]);
			expect(host.count("rebase_skip")).toBe(0);
		});

		it("skips without asking beside an untracked file, which git leaves in place", async () => {
			host.holds({
				conflicted: [aConflict("src/a.ts")],
				unstaged: [makeFile("notes.md", "New")],
			});
			await host.open();

			await press("Skip");

			expect(host.dialog.questions).toEqual([]);
			expect(host.count("rebase_skip")).toBe(1);
		});

		describe("with no commit left to apply", () => {
			beforeEach(() => {
				host.stops(aRebase({ commit: null }));
			});

			it("says a skip goes on with the rest", async () => {
				await host.open();

				expect(screen.getByRole("button", { name: "Skip" })).toHaveAttribute(
					"data-tooltip",
					"Go on with the rest",
				);
			});

			it.each(["staged", "unstaged"])(
				"asks before a skip discards %s changes",
				async (section) => {
					host.holds({ [section]: [makeFile("src/a.ts")] });
					await host.open();

					await press("Skip");

					expect(host.dialog.questions).toEqual([
						"Skip to the next step? This will discard your uncommitted changes. This cannot be undone.",
					]);
					expect(host.count("rebase_skip")).toBe(0);
				},
			);

			it("says the rebase completed once a skip lands the last commit", async () => {
				host.seedResponse("rebase_skip", LANDED);
				await host.open();

				await press("Skip");

				expect(toastsShown()).toEqual([
					{ message: "Rebase completed", kind: "success" },
				]);
			});

			it("says nothing when a skip stops at the next step, which the panel shows", async () => {
				host.seedResponse("rebase_skip", aStopOf("rebase"));
				await host.open();

				await press("Skip");

				expect(toastsShown()).toEqual([]);
			});
		});

		it.each<{
			running: string;
			others: readonly string[];
			command: CommandName;
		}>([
			{
				running: "Continue Rebase",
				others: ["Skip", "Abort"],
				command: "rebase_continue",
			},
			{
				running: "Skip",
				others: ["Continue Rebase", "Abort"],
				command: "rebase_skip",
			},
			{
				running: "Abort",
				others: ["Continue Rebase", "Skip"],
				command: "rebase_abort",
			},
		])(
			"shows $running as busy under its own label and holds the others while it runs",
			async ({ running, others, command }) => {
				host.dialog.confirms();
				host.holdNextReply(command);
				await host.open();

				await press(running);

				expect(buttonStates(running, ...others)).toEqual([
					{ name: running, busy: true, disabled: false },
					{ name: others[0], busy: false, disabled: true },
					{ name: others[1], busy: false, disabled: true },
				]);
			},
		);
	});

	it.each(["cherry_pick", "revert"] as const)(
		"keeps Continue off while a stopped %s still has a conflicted file",
		async (kind) => {
			host.stops({ kind, commit: null });
			host.holds({ conflicted: [aConflict("src/a.ts")] });

			await host.open();

			expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
		},
	);
});
