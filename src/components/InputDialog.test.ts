import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { describe, expect, it } from "vitest";
import { press } from "../__tests__/helpers/press-button.js";
import { showInputDialog } from "../__tests__/helpers/shown-input-dialog.js";
import InputDialog from "./InputDialog.svelte";

const nameField = () => screen.getByRole("textbox", { name: /^Branch name/ });

const writeName = (value: string) =>
	fireEvent.input(nameField(), { target: { value } });

describe(InputDialog, () => {
	it("opens as a modal named by its title", () => {
		showInputDialog();

		expect(
			screen.getByRole("dialog", { name: "Create Branch" }),
		).toHaveAttribute("open");
	});

	it("names each field by its label", () => {
		showInputDialog();

		expect(nameField()).toHaveAttribute("placeholder", "feature/...");
	});

	it("marks a required field", () => {
		showInputDialog();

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

	it("draws the confirm as the primary action beside a plain cancel", () => {
		showInputDialog();

		expect(screen.getByText("OK")).toHaveClass("bg-accent");
		expect(screen.getByText("Cancel")).toHaveClass("border-border");
	});

	it("names its buttons as it is told", () => {
		showInputDialog({ confirmLabel: "Create", cancelLabel: "Dismiss" });

		expect(screen.getByText("Create")).toBeInTheDocument();
		expect(screen.getByText("Dismiss")).toBeInTheDocument();
	});

	describe("submitting", () => {
		it("waits for a required field", () => {
			showInputDialog();

			expect(screen.getByText("OK")).toBeDisabled();
		});

		it("is offered once the required field is filled", async () => {
			showInputDialog();

			await writeName("my-branch");

			expect(screen.getByText("OK")).toBeEnabled();
		});

		it("answers with what each field holds", async () => {
			const answers = showInputDialog();
			await writeName("my-branch");

			await press("OK");

			expect(answers).toEqual([{ submitted: { name: "my-branch" } }]);
		});

		it("answers from the field on Enter", async () => {
			const answers = showInputDialog();
			await writeName("my-branch");

			await fireEvent.keyDown(nameField(), { key: "Enter" });

			expect(answers).toEqual([{ submitted: { name: "my-branch" } }]);
		});

		it("drops the whitespace around a single line", async () => {
			const answers = showInputDialog();
			await writeName("  my-branch \n");

			await press("OK");

			expect(answers).toEqual([{ submitted: { name: "my-branch" } }]);
		});

		it("keeps several lines as typed", async () => {
			const answers = showInputDialog({
				fields: [{ key: "message", label: "Message", multiline: true }],
			});
			await fireEvent.input(screen.getByRole("textbox"), {
				target: { value: "  indented\n" },
			});

			await press("OK");

			expect(answers).toEqual([{ submitted: { message: "  indented\n" } }]);
		});
	});

	describe("cancelling", () => {
		it("answers from its button", async () => {
			const answers = showInputDialog();

			await press("Cancel");

			expect(answers).toEqual(["cancelled"]);
		});

		it("answers when the dialog is cancelled", async () => {
			const answers = showInputDialog();

			await fireEvent(screen.getByRole("dialog"), new Event("cancel"));

			expect(answers).toEqual(["cancelled"]);
		});

		it("answers from a field on Escape", async () => {
			const answers = showInputDialog();

			await fireEvent.keyDown(nameField(), { key: "Escape" });

			expect(answers).toEqual(["cancelled"]);
		});
	});
});
