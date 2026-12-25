import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { aConflict } from "../../__tests__/helpers/factories.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { errorsShown } from "../../__tests__/helpers/shown-toasts.js";
import { StagingHost } from "../../__tests__/helpers/staging-host.js";
import { buttonStates } from "../../__tests__/helpers/staging-panel.js";
import type { OperationType } from "../../lib/command-replies.js";
import type { CommandName } from "../../lib/invoke.js";
import StagingPanel from "./StagingPanel.svelte";

let host: StagingHost;

beforeEach(() => {
	host = StagingHost.untilTestEnds();
});

describe(StagingPanel, () => {
	describe("while a rebase is stopped at a commit", () => {
		beforeEach(() => {
			host.stops({
				op_type: "Rebase",
				progress: "2/5",
				rebase_message: "reword the parser",
			});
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
			host.stops({
				op_type: "Rebase",
				target_branch: null,
				onto_oid: onto,
				progress: "2/5",
			});
			await host.open();

			await press("7d6008b");

			expect(host.clipboard.text).toBe(onto);
		});

		it("shows the commit's message in the text font", async () => {
			await host.open();

			const summary = screen.getByPlaceholderText("Commit message summary");

			expect(summary).toHaveValue("reword the parser");
			expect(summary).toHaveClass("font-prose");
		});

		it("shows every line of the commit's message", async () => {
			host.stops({
				op_type: "Rebase",
				progress: "2/5",
				rebase_message: "#12 reword the parser\n\n# Why\nit is slow",
			});

			await host.open();

			expect(screen.getByPlaceholderText("Commit message summary")).toHaveValue(
				"#12 reword the parser",
			);
			expect(screen.getByPlaceholderText("Description (optional)")).toHaveValue(
				"# Why\nit is slow",
			);
		});

		it("keeps what the user typed when a change leaves the rebase at the same commit", async () => {
			await host.open();
			const summary = screen.getByPlaceholderText("Commit message summary");
			await fireEvent.input(summary, { target: { value: "reword the lexer" } });

			await host.reportChange();

			expect(host.count("get_operation_state")).toBe(2);
			expect(summary).toHaveValue("reword the lexer");
		});

		it("reports a continue git refused in git's own words, even when they name a conflict", async () => {
			const refusal =
				"error: Your local changes to the following files would be overwritten by merge:\n\tsrc/conflict.rs";
			host.refuses("rebase_continue", {
				code: "rebase_error",
				message: refusal,
			});
			await host.open();

			await press("Continue Rebase");

			expect(errorsShown()).toEqual([refusal]);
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

	it.each<OperationType>(["CherryPick", "Revert"])(
		"keeps Continue off while a stopped %s still has a conflicted file",
		async (operation) => {
			host.stops({ op_type: operation });
			host.holds({ conflicted: [aConflict("src/a.ts")] });

			await host.open();

			expect(screen.getByRole("button", { name: "Continue" })).toBeDisabled();
		},
	);
});
