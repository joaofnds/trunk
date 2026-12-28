import { fireEvent, screen } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { tooltipOver } from "../../__tests__/helpers/hovered-tooltip.js";
import { aMarkup } from "../../__tests__/helpers/markup.js";
import { press } from "../../__tests__/helpers/press-button.js";
import { repliesShown } from "../../__tests__/helpers/replies-shown.js";
import { RepositoryReadHost } from "../../__tests__/helpers/repository-read-host.js";
import {
	frameOf,
	showCommentEditor,
	typeMarked,
} from "../../__tests__/helpers/review/shown-comment-editor.js";
import { runOnPlatform } from "../../__tests__/helpers/run-on-platform.js";
import CommentEditor from "./CommentEditor.svelte";

let host: RepositoryReadHost;

beforeEach(() => {
	host = RepositoryReadHost.untilTestEnds();
});

describe(CommentEditor, () => {
	it.each([
		["Cmd+Enter", { metaKey: true }],
		["Ctrl+Enter", { ctrlKey: true }],
	])("submits on %s", async (_, modifier) => {
		const { calls, field } = showCommentEditor({ text: "looks good" });

		await fireEvent.keyDown(field, { key: "Enter", ...modifier });

		expect(calls).toEqual(["send"]);
	});

	it("keeps a plain Enter for a new line", async () => {
		const { calls, field } = showCommentEditor({ text: "first line" });

		const typed = await fireEvent.keyDown(field, { key: "Enter" });

		expect(typed).toBe(true);
		expect(calls).toEqual([]);
	});

	it("continues a list on Enter", async () => {
		const { field } = showCommentEditor();
		await typeMarked(field, "- one");

		await fireEvent.keyDown(field, { key: "Enter" });

		expect(field.value).toBe("- one\n- ");
	});

	it("keeps Shift+Enter a plain new line inside a list", async () => {
		const { field } = showCommentEditor();
		await typeMarked(field, "- one");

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
		const { field } = showCommentEditor();
		await typeMarked(field, "a [word]");

		await fireEvent.keyDown(field, { key, metaKey: true });

		expect(field.value).toBe(`a ${mark}word${mark}`);
	});

	describe("off macOS", () => {
		beforeEach(() => {
			runOnPlatform("Win32");
		});

		it("names the submit shortcut by the keys the keyboard has", () => {
			showCommentEditor();

			expect(screen.getByText(/to comment/)).toHaveTextContent(
				"Ctrl↵ to comment",
			);
		});

		it("wraps the selection on Ctrl+B", async () => {
			const { field } = showCommentEditor();
			await typeMarked(field, "a [word]");

			await fireEvent.keyDown(field, { key: "b", ctrlKey: true });

			expect(field.value).toBe("a **word**");
		});
	});

	describe("on macOS", () => {
		beforeEach(() => {
			runOnPlatform("MacIntel");
		});

		it("submits on Ctrl+Enter", async () => {
			const { calls, field } = showCommentEditor({ text: "looks good" });

			await fireEvent.keyDown(field, { key: "Enter", ctrlKey: true });

			expect(calls).toEqual(["send"]);
		});

		it.each(["a", "b", "e", "i", "k"])(
			"leaves Ctrl+%s to the field's own line editing",
			async (key) => {
				const { field } = showCommentEditor();
				await typeMarked(field, "a [word]");

				const typed = await fireEvent.keyDown(field, { key, ctrlKey: true });

				expect(typed).toBe(true);
				expect(field.value).toBe("a word");
			},
		);

		it("wraps the selection on Cmd+E", async () => {
			const { field } = showCommentEditor();
			await typeMarked(field, "a [word]");

			await fireEvent.keyDown(field, { key: "e", metaKey: true });

			expect(field.value).toBe("a `word`");
		});
	});

	it("links the selection on Cmd+K, without reaching the app's shortcuts", async () => {
		const { field } = showCommentEditor();
		await typeMarked(field, "see [docs]");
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
		const { field } = showCommentEditor();
		await typeMarked(field, "one");

		await fireEvent.keyDown(field, {
			key: "x",
			code,
			metaKey: true,
			shiftKey: true,
		});

		expect(field.value).toBe(after);
	});

	it("links the selection to a pasted url", async () => {
		const { field } = showCommentEditor();
		await typeMarked(field, "see [this]");

		await fireEvent.paste(field, {
			clipboardData: { getData: () => "https://example.com" },
		});

		expect(field.value).toBe("see [this](https://example.com)");
	});

	it("submits from its button", async () => {
		const { calls } = showCommentEditor({ text: "looks good" });

		await fireEvent.click(screen.getByRole("button", { name: "Comment" }));

		expect(calls).toEqual(["send"]);
	});

	it("cancels from its button", async () => {
		const { calls } = showCommentEditor({ text: "looks good" });

		await fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

		expect(calls).toEqual(["cancel"]);
	});

	it("takes the focus when it opens", () => {
		const { field } = showCommentEditor();
		expect(field).toHaveFocus();
	});

	describe("preview", () => {
		it("shows the comment as it will render", async () => {
			host.seedResponse(
				"render_comment_preview",
				aMarkup("<p><strong>looks good</strong></p>"),
			);
			const { field } = showCommentEditor({ text: "**looks good**" });

			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));

			expect(await screen.findByText("looks good")).toBeVisible();
			expect(field).not.toBeVisible();
			expect(host.sent("render_comment_preview")).toEqual([
				{ text: "**looks good**" },
			]);
		});

		it("says where a link leads", async () => {
			host.seedResponse(
				"render_comment_preview",
				aMarkup('<p>the <a href="docs/install.md">guide</a></p>'),
			);
			showCommentEditor({ text: "the [guide](docs/install.md)" });

			await press("Preview");

			expect(tooltipOver(await screen.findByRole("link"))).toBe(
				"docs/install.md",
			);
		});

		it("keeps the current preview when an earlier render arrives late", async () => {
			const first = host.holdNextReply("render_comment_preview");
			host.seedResponse(
				"render_comment_preview",
				aMarkup("<p>Second version</p>"),
			);
			const { field } = showCommentEditor({ text: "First version" });
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			await fireEvent.click(screen.getByRole("button", { name: "Write" }));
			await typeMarked(field, "Second version");
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			expect(
				await screen.findByText("Second version", { selector: "p" }),
			).toBeVisible();

			first.release(aMarkup("<p>First version</p>"));
			await repliesShown();

			expect(
				screen.getByText("Second version", { selector: "p" }),
			).toBeVisible();
		});

		it("opens on Cmd+Shift+P", async () => {
			host.seedResponse("render_comment_preview", aMarkup("<p>looks good</p>"));
			const { field } = showCommentEditor({ text: "looks good" });

			await fireEvent.keyDown(field, {
				key: "p",
				code: "KeyP",
				metaKey: true,
				shiftKey: true,
			});

			expect(await screen.findByText("looks good")).toBeVisible();
		});

		it("goes back to writing with the field focused", async () => {
			host.seedResponse("render_comment_preview", aMarkup("<p>looks good</p>"));
			const { field } = showCommentEditor({ text: "looks good" });
			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));
			await screen.findByText("looks good");

			await fireEvent.click(screen.getByRole("button", { name: "Write" }));

			expect(field).toBeVisible();
			expect(field).toHaveFocus();
		});

		it("leaves an empty reply ready to write when its preview is cancelled", async () => {
			const { field, calls } = showCommentEditor({ collapsible: true });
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
			showCommentEditor();

			await fireEvent.click(screen.getByRole("button", { name: "Preview" }));

			expect(screen.getByText("Nothing to preview")).toBeVisible();
			expect(host.requests).toEqual([]);
		});
	});

	describe("in a review that holds a batch", () => {
		it("adds the comment to it from the button and from Cmd+Enter", async () => {
			const { calls, field } = showCommentEditor({
				text: "nit",
				batch: "join",
			});

			await fireEvent.click(
				screen.getByRole("button", { name: "Add to Batch" }),
			);
			await fireEvent.keyDown(field, { key: "Enter", metaKey: true });

			expect(calls).toEqual(["hold", "hold"]);
		});

		it("offers no way to send the comment alone or to start another", () => {
			showCommentEditor({ text: "nit", batch: "join" });

			expect(
				screen.queryByRole("button", { name: /^(Comment|Start a batch)$/ }),
			).not.toBeInTheDocument();
		});

		it("holds its button busy while the comment is saved", () => {
			showCommentEditor({ text: "nit", batch: "join", busy: "hold" });

			expect(
				screen.getByRole("button", { name: "Add to Batch" }),
			).toHaveAttribute("aria-busy", "true");
		});
	});

	it("offers no batch to an edit", () => {
		showCommentEditor({ text: "nit", batch: "none" });

		expect(
			screen.queryByRole("button", { name: "Start a Batch" }),
		).not.toBeInTheDocument();
	});

	describe("when submitting is disabled", () => {
		it("ignores Cmd+Enter", async () => {
			const { calls, field } = showCommentEditor({ savable: false });

			await fireEvent.keyDown(field, { key: "Enter", metaKey: true });

			expect(calls).toEqual([]);
		});
	});

	describe("while its comment is being saved", () => {
		it("holds submit busy and the others unavailable while submit runs", () => {
			showCommentEditor({ text: "looks good", busy: "send" });

			const submit = screen.getByRole("button", { name: "Comment" });
			expect(submit).toHaveAttribute("aria-busy", "true");
			expect(submit).toBeEnabled();
			expect(
				screen.getByRole("button", { name: "Start a Batch" }),
			).toBeDisabled();
			expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
		});

		it("holds the batch busy and the others unavailable while the batch runs", () => {
			showCommentEditor({ text: "looks good", busy: "hold" });

			const batch = screen.getByRole("button", { name: "Start a Batch" });
			expect(batch).toHaveAttribute("aria-busy", "true");
			expect(batch).toBeEnabled();
			expect(screen.getByRole("button", { name: "Comment" })).toBeDisabled();
			expect(screen.getByRole("button", { name: "Cancel" })).toBeDisabled();
		});

		it("holds cancel busy and the others unavailable while cancel runs", () => {
			showCommentEditor({ text: "looks good", busy: "cancel" });

			const cancel = screen.getByRole("button", { name: "Cancel" });
			expect(cancel).toHaveAttribute("aria-busy", "true");
			expect(cancel).toBeEnabled();
			expect(screen.getByRole("button", { name: "Comment" })).toBeDisabled();
			expect(
				screen.getByRole("button", { name: "Start a Batch" }),
			).toBeDisabled();
		});

		it("ignores Cmd+Enter", async () => {
			const { calls, field } = showCommentEditor({
				text: "looks good",
				busy: "send",
			});

			await fireEvent.keyDown(field, { key: "Enter", metaKey: true });

			expect(calls).toEqual([]);
		});

		it("keeps the editor open on Escape", async () => {
			const { calls, field } = showCommentEditor({
				text: "looks good",
				busy: "send",
				escapeKey: "cancels",
			});

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(calls).toEqual([]);
		});

		it("keeps the text readable", () => {
			const { field } = showCommentEditor({ text: "looks good", busy: "send" });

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
				const { draft, field } = showCommentEditor({ text, busy: "send" });
				field.setSelectionRange(start, end);

				await edit(field);

				expect(field.value).toBe(text);
				expect(draft.texts).toEqual([]);
			},
		);
	});

	describe("when Escape is pressed", () => {
		it("cancels where Escape cancels", async () => {
			const { calls, field } = showCommentEditor({ escapeKey: "cancels" });

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(calls).toEqual(["cancel"]);
		});

		it("only lets go of the focus where Escape leaves the field", async () => {
			const { calls, field } = showCommentEditor({ escapeKey: "leaves" });

			await fireEvent.keyDown(field, { key: "Escape" });

			expect(field).not.toHaveFocus();
			expect(calls).toEqual([]);
		});
	});

	describe("when collapsible", () => {
		it("waits for a click to take the focus", () => {
			const { field } = showCommentEditor({ collapsible: true });
			expect(field).not.toHaveFocus();
		});

		it("rests without its actions", () => {
			showCommentEditor({ collapsible: true });
			expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
		});

		it("opens its actions once the field takes the focus", async () => {
			const { field } = showCommentEditor({ collapsible: true });

			await fireEvent.focusIn(field);

			expect(screen.getByRole("button", { name: "Cancel" })).toBeVisible();
		});

		it("keeps its actions open while it holds text", () => {
			showCommentEditor({ collapsible: true, text: "half a thought" });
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
			const { field } = showCommentEditor();

			field.focus();

			const frame = getComputedStyle(frameOf(field));
			expect(frame.boxShadow).toBe(FOCUSED);
			expect(frame.outlineStyle).not.toBe("solid");
		});

		it("rests its frame once the focus leaves", () => {
			const { field } = showCommentEditor();
			field.focus();

			field.blur();

			expect(getComputedStyle(frameOf(field)).boxShadow).not.toBe(FOCUSED);
		});
	});
});
