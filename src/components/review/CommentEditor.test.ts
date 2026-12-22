import { fireEvent, render, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { safeInvoke } from "../../lib/invoke.js";
import type { Markup } from "../../lib/markup.js";
import type { CommentAction } from "../../lib/review-composer.svelte.js";
import CommentEditor from "./CommentEditor.svelte";

vi.mock("../../lib/invoke.js", async () => {
	const actual = await vi.importActual<typeof import("../../lib/invoke.js")>(
		"../../lib/invoke.js",
	);
	return { ...actual, safeInvoke: vi.fn() };
});

beforeEach(() => {
	vi.mocked(safeInvoke).mockReset();
});

function renderEditor(
	overrides: Partial<{
		text: string;
		submitDisabled: boolean;
		busy: CommentAction;
		onescape: () => void;
		collapsible: boolean;
	}> = {},
) {
	const calls: string[] = [];
	const props = {
		text: "",
		label: "Comment",
		placeholder: "Leave a comment",
		submitLabel: "Comment",
		submitDisabled: false,
		onsubmit: () => calls.push("submit"),
		onhold: () => calls.push("hold"),
		oncancel: () => calls.push("cancel"),
		oninput: () => calls.push("input"),
		...overrides,
	};
	render(CommentEditor, { props });
	const field = screen.getByRole("textbox", {
		name: "Comment",
	}) as HTMLTextAreaElement;
	return { calls, field };
}

function frameOf(field: HTMLElement): Element {
	const frame = field.closest(".comment-editor-framed");
	if (!frame) throw new Error("the field sits in no frame");
	return frame;
}

async function type(field: HTMLTextAreaElement, marked: string) {
	const start = marked.indexOf("[");
	const value = marked.replace("[", "").replace("]", "");
	await fireEvent.input(field, { target: { value } });
	if (start >= 0) field.setSelectionRange(start, marked.indexOf("]") - 1);
	else field.setSelectionRange(value.length, value.length);
}

describe("CommentEditor", () => {
	it.each([
		["Cmd+Enter", { metaKey: true }],
		["Ctrl+Enter", { ctrlKey: true }],
	])("submits on %s", async (_, modifier) => {
		const { calls, field } = renderEditor({ text: "looks good" });

		await fireEvent.keyDown(field, { key: "Enter", ...modifier });

		expect(calls).toEqual(["submit"]);
	});

	it("keeps a plain Enter for a new line", async () => {
		const { calls, field } = renderEditor({ text: "first line" });

		const typed = await fireEvent.keyDown(field, { key: "Enter" });

		expect(typed).toBe(true);
		expect(calls).toEqual([]);
	});

	it("continues a list on Enter", async () => {
		const { field } = renderEditor();
		await type(field, "- one");

		await fireEvent.keyDown(field, { key: "Enter" });

		expect(field.value).toBe("- one\n- ");
	});

	it("keeps Shift+Enter a plain new line inside a list", async () => {
		const { field } = renderEditor();
		await type(field, "- one");

		const typed = await fireEvent.keyDown(field, {
			key: "Enter",
			shiftKey: true,
		});

		expect(typed).toBe(true);
		expect(field.value).toBe("- one");
	});

	it.each([
		["b", "**"],
		["i", "_"],
		["e", "`"],
	])("wraps the selection on Cmd+%s", async (key, mark) => {
		const { field } = renderEditor();
		await type(field, "a [word]");

		await fireEvent.keyDown(field, { key, metaKey: true });

		expect(field.value).toBe(`a ${mark}word${mark}`);
	});

	describe("off macOS", () => {
		beforeEach(() => {
			vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
		});

		afterEach(() => {
			vi.restoreAllMocks();
		});

		it("wraps the selection on Ctrl+B", async () => {
			const { field } = renderEditor();
			await type(field, "a [word]");

			await fireEvent.keyDown(field, { key: "b", ctrlKey: true });

			expect(field.value).toBe("a **word**");
		});
	});

	describe("on macOS", () => {
		beforeEach(() => {
			vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
		});

		afterEach(() => {
			vi.restoreAllMocks();
		});

		it("submits on Ctrl+Enter", async () => {
			const { calls, field } = renderEditor({ text: "looks good" });

			await fireEvent.keyDown(field, { key: "Enter", ctrlKey: true });

			expect(calls).toEqual(["submit"]);
		});

		it.each(["a", "b", "e", "i", "k"])(
			"leaves Ctrl+%s to the field's own line editing",
			async (key) => {
				const { field } = renderEditor();
				await type(field, "a [word]");

				const typed = await fireEvent.keyDown(field, { key, ctrlKey: true });

				expect(typed).toBe(true);
				expect(field.value).toBe("a word");
			},
		);

		it("wraps the selection on Cmd+E", async () => {
			const { field } = renderEditor();
			await type(field, "a [word]");

			await fireEvent.keyDown(field, { key: "e", metaKey: true });

			expect(field.value).toBe("a `word`");
		});
	});

	it("links the selection on Cmd+K, without reaching the app's shortcuts", async () => {
		const { field } = renderEditor();
		await type(field, "see [docs]");
		const reached: string[] = [];
		const listener = (event: KeyboardEvent) => reached.push(event.key);
		window.addEventListener("keydown", listener);

		await fireEvent.keyDown(field, { key: "k", metaKey: true });

		window.removeEventListener("keydown", listener);
		expect(field.value).toBe("see [docs](url)");
		expect(reached).toEqual([]);
	});

	it.each([
		["Digit8", "- one"],
		["Digit7", "1. one"],
		["Period", "> one"],
	])("prefixes the line on Cmd+Shift+%s", async (code, after) => {
		const { field } = renderEditor();
		await type(field, "one");

		await fireEvent.keyDown(field, {
			key: "x",
			code,
			metaKey: true,
			shiftKey: true,
		});

		expect(field.value).toBe(after);
	});

	it("links the selection to a pasted url", async () => {
		const { field } = renderEditor();
		await type(field, "see [this]");

		await fireEvent.paste(field, {
			clipboardData: { getData: () => "https://example.com" },
		});

		expect(field.value).toBe("see [this](https://example.com)");
	});

	it("submits from its button", async () => {
		const { calls } = renderEditor({ text: "looks good" });

		await fireEvent.click(screen.getByRole("button", { name: "Comment" }));

		expect(calls).toEqual(["submit"]);
	});

	it("cancels from its button", async () => {
		const { calls } = renderEditor({ text: "looks good" });

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(calls).toEqual(["cancel"]);
	});

	it("takes the focus when it opens", () => {
		const { field } = renderEditor();
		expect(field).toHaveFocus();
	});

	it("grows with its text", async () => {
		const { field } = renderEditor();

		await type(field, "one\ntwo\nthree");

		expect(field.parentElement).toHaveAttribute(
			"data-value",
			"one\ntwo\nthree",
		);
	});

	describe("preview", () => {
		it("shows the comment as it will render", async () => {
			vi.mocked(safeInvoke).mockResolvedValueOnce(
				aMarkup("<p><strong>looks good</strong></p>"),
			);
			const { field } = renderEditor({ text: "**looks good**" });

			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));

			expect(await screen.findByText("looks good")).toBeVisible();
			expect(field).not.toBeVisible();
			expect(vi.mocked(safeInvoke).mock.calls).toEqual([
				["render_comment_preview", { text: "**looks good**" }],
			]);
		});

		it("keeps the current preview when an earlier render arrives late", async () => {
			let finishFirst!: (html: Markup) => void;
			const first = new Promise<Markup>((resolve) => {
				finishFirst = resolve;
			});
			vi.mocked(safeInvoke)
				.mockReturnValueOnce(first)
				.mockResolvedValueOnce(aMarkup("<p>Second version</p>"));
			const { field } = renderEditor({ text: "First version" });
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			await fireEvent.click(screen.getByRole("button", { name: "Write" }));
			await type(field, "Second version");
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			expect(
				await screen.findByText("Second version", { selector: "p" }),
			).toBeVisible();

			finishFirst(aMarkup("<p>First version</p>"));
			await first;
			await tick();

			expect(
				screen.getByText("Second version", { selector: "p" }),
			).toBeVisible();
		});

		it("opens on Cmd+Shift+P", async () => {
			vi.mocked(safeInvoke).mockResolvedValueOnce(aMarkup("<p>looks good</p>"));
			const { field } = renderEditor({ text: "looks good" });

			await fireEvent.keyDown(field, {
				key: "p",
				code: "KeyP",
				metaKey: true,
				shiftKey: true,
			});

			expect(await screen.findByText("looks good")).toBeVisible();
		});

		it("goes back to writing with the field focused", async () => {
			vi.mocked(safeInvoke).mockResolvedValueOnce(aMarkup("<p>looks good</p>"));
			const { field } = renderEditor({ text: "looks good" });
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			await screen.findByText("looks good");

			await fireEvent.click(screen.getByRole("button", { name: "Write" }));

			expect(field).toBeVisible();
			expect(field).toHaveFocus();
		});

		it("leaves an empty reply ready to write when its preview is cancelled", async () => {
			const { field, calls } = renderEditor({ collapsible: true });
			field.focus();
			await tick();
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			expect(screen.getByText("Nothing to preview")).toBeVisible();

			await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

			expect(calls).toEqual(["cancel"]);
			expect(field).toBeVisible();
			expect(screen.queryByText("Nothing to preview")).toBeNull();
		});

		it("says an empty comment has nothing to preview", async () => {
			renderEditor();

			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));

			expect(screen.getByText("Nothing to preview")).toBeVisible();
			expect(vi.mocked(safeInvoke)).not.toHaveBeenCalled();
		});
	});

	describe("when submitting is disabled", () => {
		it("ignores Cmd+Enter", async () => {
			const { calls, field } = renderEditor({ submitDisabled: true });

			await fireEvent.keyDown(field, { key: "Enter", metaKey: true });

			expect(calls).toEqual([]);
		});
	});

	describe("while its comment is being saved", () => {
		it("holds submit busy and the others unavailable while submit runs", () => {
			renderEditor({ text: "looks good", busy: "submit" });

			const submit = screen.getByRole("button", { name: "Comment" });
			expect(submit).toHaveAttribute("aria-busy", "true");
			expect(submit).toBeEnabled();
			expect(
				screen.getByRole("button", { name: "Start a batch" }),
			).toBeDisabled();
			expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
		});

		it("holds the batch busy and the others unavailable while the batch runs", () => {
			renderEditor({ text: "looks good", busy: "hold" });

			const batch = screen.getByRole("button", { name: "Start a batch" });
			expect(batch).toHaveAttribute("aria-busy", "true");
			expect(batch).toBeEnabled();
			expect(screen.getByRole("button", { name: "Comment" })).toBeDisabled();
			expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
		});

		it("holds cancel busy and the others unavailable while cancel runs", () => {
			renderEditor({ text: "looks good", busy: "cancel" });

			const cancel = screen.getByRole("button", { name: "Cancel" });
			expect(cancel).toHaveAttribute("aria-busy", "true");
			expect(cancel).toBeEnabled();
			expect(screen.getByRole("button", { name: "Comment" })).toBeDisabled();
			expect(
				screen.getByRole("button", { name: "Start a batch" }),
			).toBeDisabled();
		});

		it("ignores Cmd+Enter", async () => {
			const { calls, field } = renderEditor({
				text: "looks good",
				busy: "submit",
			});

			await fireEvent.keyDown(field, { key: "Enter", metaKey: true });

			expect(calls).toEqual([]);
		});

		it("keeps the editor open on Escape", async () => {
			const escaped: string[] = [];
			const { field } = renderEditor({
				text: "looks good",
				busy: "submit",
				onescape: () => escaped.push("escape"),
			});

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(escaped).toEqual([]);
		});

		it("keeps the text readable", () => {
			const { field } = renderEditor({ text: "looks good", busy: "submit" });

			expect(field).toHaveAttribute("readonly");
			expect(field).toBeEnabled();
		});

		it.each([
			[
				"Enter continues a list",
				"- one",
				[5, 5],
				(field: HTMLTextAreaElement) =>
					fireEvent.keyDown(field, { key: "Enter" }),
			],
			[
				"Cmd+B wraps the selection",
				"a word",
				[2, 6],
				(field: HTMLTextAreaElement) =>
					fireEvent.keyDown(field, { key: "b", metaKey: true }),
			],
			[
				"a pasted url links the selection",
				"see this",
				[4, 8],
				(field: HTMLTextAreaElement) =>
					fireEvent.paste(field, {
						clipboardData: { getData: () => "https://example.com" },
					}),
			],
		] as const)(
			"leaves the text as it was when %s",
			async (_, text, [start, end], edit) => {
				const { calls, field } = renderEditor({ text, busy: "submit" });
				field.setSelectionRange(start, end);

				await edit(field);

				expect(field.value).toBe(text);
				expect(calls).toEqual([]);
			},
		);
	});

	describe("when Escape is pressed", () => {
		it("hands it to the host", async () => {
			const escaped: string[] = [];
			const { field } = renderEditor({
				onescape: () => escaped.push("escape"),
			});

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(escaped).toEqual(["escape"]);
		});

		it("lets go of the focus when the host takes nothing", async () => {
			const { field } = renderEditor();

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(field).not.toHaveFocus();
		});
	});

	describe("when collapsible", () => {
		it("waits for a click to take the focus", () => {
			const { field } = renderEditor({ collapsible: true });
			expect(field).not.toHaveFocus();
		});

		it("rests without its actions", () => {
			renderEditor({ collapsible: true });
			expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
		});

		it("opens its actions once the field takes the focus", async () => {
			const { field } = renderEditor({ collapsible: true });

			await fireEvent.focusIn(field);

			expect(screen.getByRole("button", { name: "Cancel" })).toBeVisible();
		});

		it("keeps its actions open while it holds text", () => {
			renderEditor({ collapsible: true, text: "half a thought" });
			expect(screen.getByRole("button", { name: "Cancel" })).toBeVisible();
		});
	});

	describe("framed", () => {
		const FOCUSED = "rgb(4, 5, 6) 0px 0px 0px 1px inset";

		beforeEach(() => {
			document.documentElement.style.setProperty(
				"--shadow-field-focus",
				FOCUSED,
			);
		});

		afterEach(() => {
			document.documentElement.style.removeProperty("--shadow-field-focus");
		});

		it("steps its frame up to a field's focused frame while its field has the focus, and draws no ring", () => {
			const { field } = renderEditor();

			field.focus();

			const frame = getComputedStyle(frameOf(field));
			expect(frame.boxShadow).toBe(FOCUSED);
			expect(frame.outlineStyle).not.toBe("solid");
		});

		it("rests its frame once the focus leaves", () => {
			const { field } = renderEditor();
			field.focus();

			field.blur();

			expect(getComputedStyle(frameOf(field)).boxShadow).not.toBe(FOCUSED);
		});
	});
});
