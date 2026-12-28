import { fireEvent, screen } from "@testing-library/svelte";
import { beforeEach, describe, expect, it } from "vitest";
import { ShownMessageEditor } from "../../__tests__/helpers/repo/shown-message-editor.js";
import MessageEditor from "./MessageEditor.svelte";

describe(MessageEditor, () => {
	let editor: ShownMessageEditor;

	beforeEach(() => {
		editor = new ShownMessageEditor();
	});

	it("shows nothing until a message is opened in it", () => {
		expect(editor.dialog).toBeNull();
	});

	it("opens as a modal named for the message it edits", async () => {
		await editor.open("x", "Revert Commit Message");

		expect(
			screen.getByRole("dialog", { name: "Revert Commit Message" }),
		).toHaveAttribute("open");
		expect(screen.getByText("Revert Commit Message")).toBeVisible();
	});

	it("starts on the message as git wrote it, ready to type", async () => {
		const written = "Merge branch 'foo'\n\n# comments preserved verbatim";

		await editor.open(written);

		expect(editor.field).toHaveValue(written);
		expect(editor.field).toHaveFocus();
	});

	it("draws Commit as the primary action beside a plain Cancel", async () => {
		await editor.open("x");

		expect(screen.getByRole("button", { name: "Commit" })).toHaveClass(
			"bg-accent",
		);
		expect(screen.getByRole("button", { name: "Cancel" })).toHaveClass(
			"border-border",
		);
	});

	it("answers the edited message and closes on Commit", async () => {
		const { answer } = await editor.open("");
		await editor.write("msg\n\n");

		await editor.commit();

		expect(await answer).toBe("msg\n\n");
		expect(editor.dialog).toBeNull();
	});

	it.each([
		["Cmd+Enter", { key: "Enter", metaKey: true }],
		["Ctrl+Enter", { key: "Enter", ctrlKey: true }],
	])("answers the edited message on %s", async (_chord, key) => {
		const { answer } = await editor.open("");
		await editor.write("ship it");

		await editor.pressKey(key);

		expect(await answer).toBe("ship it");
	});

	it.each([
		["empty", ""],
		["blank", "   \n\n  "],
	])("commits no %s message, which git refuses", async (_what, message) => {
		await editor.open(message);

		await editor.pressKey({ key: "Enter", metaKey: true });

		expect(screen.getByRole("button", { name: "Commit" })).toBeDisabled();
		expect(editor.dialog).toBeVisible();
	});

	it("answers nothing on Cancel", async () => {
		const { answer } = await editor.open("x");

		await editor.cancel();

		expect(await answer).toBeNull();
	});

	it("answers nothing when the dialog itself is cancelled", async () => {
		const { answer } = await editor.open("x");

		await fireEvent(screen.getByRole("dialog"), new Event("cancel"));

		expect(await answer).toBeNull();
	});

	it("answers nothing for a message another one takes the place of", async () => {
		const first = await editor.open("a");

		await editor.open("b");

		expect(await first.answer).toBeNull();
		expect(editor.field).toHaveValue("b");
	});
});
