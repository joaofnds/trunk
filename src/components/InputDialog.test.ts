import { cleanup, fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { press } from "../__tests__/helpers/press-button.js";
import {
	branchNameField,
	showDialogRefusing,
	showInputDialog,
	writeBranchName,
} from "../__tests__/helpers/shown-input-dialog.js";
import InputDialog from "./InputDialog.svelte";

describe(InputDialog, () => {
	it("opens as a modal named by its title", () => {
		showInputDialog();

		expect(
			screen.getByRole("dialog", { name: "Create Branch" }),
		).toHaveAttribute("open");
	});

	it("names each field by its label", () => {
		showInputDialog();

		expect(branchNameField()).toHaveAttribute("placeholder", "feature/...");
	});

	it("marks a required field", () => {
		showInputDialog();

		expect(branchNameField()).toBeRequired();
		expect(screen.getByText("*")).toBeInTheDocument();
	});

	it.each([
		["a line", false],
		["several lines", true],
	])(
		"opens on its first field when that field takes %s",
		async (_, multiline) => {
			showInputDialog({
				fields: [
					{ key: "name", label: "Name", multiline },
					{ key: "note", label: "Note" },
				],
			});

			await tick();

			expect(screen.getByLabelText("Name")).toHaveFocus();
			expect(screen.getByLabelText("Note")).not.toHaveFocus();
		},
	);

	it("draws the confirm as the primary action beside a plain cancel", async () => {
		showInputDialog();

		await writeBranchName("my-branch");

		expect(screen.getByRole("button", { name: "OK" })).toHaveClass("bg-accent");
		expect(screen.getByRole("button", { name: "Cancel" })).toHaveClass(
			"border-border",
		);
	});

	it("names its confirm button as it is told", () => {
		showInputDialog({ confirmLabel: "Create" });

		expect(screen.getByText("Create")).toBeInTheDocument();
	});

	describe("submitting", () => {
		it("waits for a required field", () => {
			showInputDialog();

			expect(screen.getByText("OK")).toBeDisabled();
		});

		it("is offered once the required field is filled", async () => {
			showInputDialog();

			await writeBranchName("my-branch");

			expect(screen.getByText("OK")).toBeEnabled();
		});

		it("answers with what each field holds", async () => {
			const answers = showInputDialog();
			await writeBranchName("my-branch");

			await press("OK");

			expect(answers).toContainEqual({ submitted: { name: "my-branch" } });
		});

		it("drops the whitespace around a single line", async () => {
			const answers = showInputDialog();
			await writeBranchName("  my-branch \n");

			await press("OK");

			expect(answers).toContainEqual({ submitted: { name: "my-branch" } });
		});

		it("keeps several lines as typed", async () => {
			const answers = showInputDialog({
				fields: [{ key: "message", label: "Message", multiline: true }],
			});
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "  indented\n" },
			});

			await press("OK");

			expect(answers).toContainEqual({
				submitted: { message: "  indented\n" },
			});
		});

		it("closes once what it asked for is done", async () => {
			const done = Promise.withResolvers<null>();
			const answers = showInputDialog({ onsubmit: () => done.promise });
			await writeBranchName("my-branch");
			await press("OK");
			expect(answers).toEqual([]);

			done.resolve(null);
			await tick();

			expect(answers).toEqual(["closed"]);
		});

		it("closes nothing once it is gone", async () => {
			const done = Promise.withResolvers<null>();
			const answers = showInputDialog({ onsubmit: () => done.promise });
			await writeBranchName("my-branch");
			await press("OK");
			cleanup();

			done.resolve(null);
			await tick();

			expect(answers).toEqual([]);
		});

		it("asks once however often its button is pressed", async () => {
			const names: unknown[] = [];
			showInputDialog({
				onsubmit: (values) => {
					names.push(values);
					return Promise.withResolvers<null>().promise;
				},
			});
			await writeBranchName("my-branch");
			await press("OK");

			await press("OK");

			expect(names).toHaveLength(1);
		});
	});

	describe("a refused field", () => {
		const REASON = "A branch named 'main' already exists";
		let answers: readonly unknown[];

		beforeEach(async () => {
			answers = showDialogRefusing(REASON);
			await writeBranchName("main");
			await press("OK");
			await tick();
		});

		it("keeps the form open on what was typed", () => {
			expect(answers).not.toContain("closed");
			expect(branchNameField()).toHaveValue("main");
		});

		it("says why under the field and puts the caret in it", () => {
			expect(branchNameField()).toBeInvalid();
			expect(branchNameField()).toHaveAccessibleDescription(REASON);
			expect(branchNameField()).toHaveFocus();
		});

		it("is no longer refused once it is edited", async () => {
			await writeBranchName("main-2");

			expect(branchNameField()).toBeValid();
			expect(screen.queryByText(REASON)).toBeNull();
		});
	});

	describe("cancelling", () => {
		it("answers from its button", async () => {
			const answers = showInputDialog();

			await press("Cancel");

			expect(answers).toEqual(["closed"]);
		});

		it("answers when the dialog is cancelled", async () => {
			const answers = showInputDialog();

			await fireEvent(screen.getByRole("dialog"), new Event("cancel"));

			expect(answers).toEqual(["closed"]);
		});
	});
});
