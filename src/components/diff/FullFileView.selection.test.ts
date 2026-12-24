import { fireEvent, render, screen, within } from "@testing-library/svelte";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
	changedFile,
	hunkWith,
	unchanged,
} from "../../__tests__/helpers/changed-file.js";
import { clockContext } from "../../__tests__/helpers/clock-context.js";
import { threadsWith } from "../../__tests__/helpers/diff-threads.js";
import { fullFileProps } from "../../__tests__/helpers/full-file-props.js";
import { restoreLayout, stubLayout } from "../../__tests__/helpers/layout-stub";
import { composerOn } from "../../__tests__/helpers/open-composer.js";
import FullFileView from "./FullFileView.svelte";

beforeEach(() => stubLayout({ width: 900, height: 400 }));
afterEach(restoreLayout);

/** A line of the file on screen the reader can start a selection from. */
function numberOf(text: string): HTMLElement {
	return within(rowOf(text)).getByRole("button", { name: /^Select/ });
}

function rowOf(text: string): HTMLElement {
	const row = screen.getByText(text).closest<HTMLElement>(".diff-line");
	if (!row) throw new Error(`no line reads "${text}"`);
	return row;
}

function commentAction(): HTMLElement | null {
	return screen.queryByRole("button", { name: /^Comment on \d+ lines?$/ });
}

function selectedLines(): (string | undefined)[] {
	return Array.from(document.querySelectorAll(".diff-line.in-selection")).map(
		(row) => row.querySelector(".diff-line-content")?.textContent.trim(),
	);
}

/** Records the lines each call names, as their places in the file. */
function lineRecorder() {
	const recorded: { path: string; lines: readonly number[] }[] = [];

	return {
		recorded,
		record: (path: string, lines: ReadonlySet<number>) => {
			recorded.push({ path, lines: Array.from(lines).sort((a, b) => a - b) });
		},
	};
}

async function dragOver(text: string, buttons = 1): Promise<void> {
	await fireEvent.mouseOver(screen.getByText(text), { buttons });
}

describe("FullFileView line selection", () => {
	it("offers no comment while nothing is selected", () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		expect(commentAction()).toBeNull();
	});

	it("selects the line whose number is clicked", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		await fireEvent.click(numberOf("added one"));

		expect(selectedLines()).toEqual(["added one"]);
	});

	it("names the line a number selects", () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		expect(numberOf("added one")).toHaveAccessibleName("Select added line 11");
	});

	it("gives a removed line no number to select it by", () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		expect(
			within(rowOf("removed one")).queryByRole("button"),
		).not.toBeInTheDocument();
	});

	it("keeps the webview from selecting text on a press", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		const proceeds = await fireEvent.mouseDown(numberOf("added one"));

		expect(proceeds).toBe(false);
	});

	it("selects from the pressed line to the one the pointer reaches", async () => {
		const { recorded, record } = lineRecorder();
		render(FullFileView, {
			props: fullFileProps({ oncommentfullfile: record }),
			context: clockContext(),
		});

		await fireEvent.mouseDown(numberOf("added one"));
		await dragOver("added three");
		await fireEvent.mouseUp(window);
		await fireEvent.keyDown(window, { key: "c" });

		expect(recorded).toEqual([{ path: "src/main.ts", lines: [1, 2, 3, 4] }]);
	});

	// WebKit reports no held button on the hovers a scroll causes mid-drag.
	it("keeps the drag alive across a hover that reports no held button", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		await fireEvent.mouseDown(numberOf("added one"));
		await dragOver("added two", 0);
		await dragOver("added two");

		expect(selectedLines()).toEqual(["added one", "added two"]);
	});

	it("leaves the selection alone on a hover that reports no held button", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		await fireEvent.mouseDown(numberOf("added one"));
		await dragOver("added two", 0);

		expect(selectedLines()).toEqual(["added one"]);
	});

	it("stops a drag at the last line before a removed one", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		await fireEvent.mouseDown(numberOf("added one"));
		await dragOver("removed one");

		expect(selectedLines()).toEqual(["added one"]);
	});

	it("follows the pointer no further once the button is released", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		await fireEvent.mouseDown(numberOf("added one"));
		await fireEvent.mouseUp(window);
		await dragOver("added three");

		expect(selectedLines()).toEqual(["added one"]);
	});

	describe("in a file longer than the pane", () => {
		const longFile = changedFile([
			hunkWith(
				"@@ -1,3000 +1,3000 @@",
				Array.from({ length: 3000 }, (_, index) =>
					unchanged(`line ${index}`, index + 1),
				),
			),
		]);

		async function scrollToLine(index: number): Promise<void> {
			const viewport = document.querySelector(".exact-virtual-viewport");
			if (!viewport) throw new Error("the file is not on screen");
			viewport.scrollTop = index * 18;
			await fireEvent.scroll(viewport);
		}

		it("extends a selection past the lines a scroll took off screen", async () => {
			render(FullFileView, {
				props: fullFileProps({ fileDiffs: [longFile] }),
				context: clockContext(),
			});

			await fireEvent.click(numberOf("line 10"));
			await scrollToLine(2500);
			await fireEvent.click(numberOf("line 2500"), { shiftKey: true });

			expect(commentAction()).toHaveAccessibleName("Comment on 2491 lines");
		});

		it("drags a selection past the lines a scroll took off screen", async () => {
			render(FullFileView, {
				props: fullFileProps({ fileDiffs: [longFile] }),
				context: clockContext(),
			});

			await fireEvent.mouseDown(numberOf("line 10"));
			await scrollToLine(2500);
			await dragOver("line 2500");

			expect(commentAction()).toHaveAccessibleName("Comment on 2491 lines");
		});
	});
});

describe("FullFileView comment on the selection", () => {
	it.each(["commit", "unstaged", "current_file"] as const)(
		"is offered in a %s diff",
		async (diffKind) => {
			render(FullFileView, {
				props: fullFileProps({ diffKind }),
				context: clockContext(),
			});

			await fireEvent.click(numberOf("added one"));

			expect(commentAction()).toHaveAccessibleName("Comment on 1 line");
		},
	);

	it("is offered while review threads are hidden", async () => {
		render(FullFileView, {
			props: fullFileProps({ threads: threadsWith({ filter: "none" }) }),
			context: clockContext(),
		});

		await fireEvent.click(numberOf("added one"));

		expect(commentAction()).toBeInTheDocument();
	});

	it("is withheld in a staged diff", async () => {
		render(FullFileView, {
			props: fullFileProps({ diffKind: "staged" }),
			context: clockContext(),
		});

		await fireEvent.click(numberOf("added one"));

		expect(commentAction()).toBeNull();
	});

	it("is withheld where the diff takes no comments", async () => {
		render(FullFileView, {
			props: fullFileProps({ takesComments: false }),
			context: clockContext(),
		});

		await fireEvent.click(numberOf("added one"));

		expect(commentAction()).toBeNull();
	});

	it("is withheld while a comment is being written", async () => {
		render(FullFileView, {
			props: fullFileProps({
				composer: composerOn(11),
			}),
			context: clockContext(),
		});

		await fireEvent.click(numberOf("added one"));

		expect(commentAction()).toBeNull();
	});

	it("is offered as soon as a press starts a selection", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });

		await fireEvent.mouseDown(numberOf("added one"));

		expect(commentAction()).toHaveAccessibleName("Comment on 1 line");
	});

	it("counts the lines of the new file a selection covers", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });
		await fireEvent.click(numberOf("added one"));

		await fireEvent.click(numberOf("added three"), { shiftKey: true });

		expect(commentAction()).toHaveAccessibleName("Comment on 3 lines");
	});

	it("sits on the last line selected", async () => {
		render(FullFileView, { props: fullFileProps(), context: clockContext() });
		await fireEvent.click(numberOf("added one"));

		await fireEvent.click(numberOf("added three"), { shiftKey: true });

		expect(rowOf("added three")).toContainElement(commentAction());
	});

	it("opens on every line selected", async () => {
		const { recorded, record } = lineRecorder();
		render(FullFileView, {
			props: fullFileProps({ oncommentfullfile: record }),
			context: clockContext(),
		});
		await fireEvent.click(numberOf("added one"));
		await fireEvent.click(numberOf("added three"), { shiftKey: true });

		await fireEvent.click(
			screen.getByRole("button", { name: "Comment on 3 lines" }),
		);

		expect(recorded).toEqual([{ path: "src/main.ts", lines: [1, 2, 3, 4] }]);
	});

	it("follows a selection extended while it is being written", async () => {
		const { recorded, record } = lineRecorder();
		render(FullFileView, {
			props: fullFileProps({ onextendcomment: record }),
			context: clockContext(),
		});

		await fireEvent.click(numberOf("added one"));
		await fireEvent.click(numberOf("added three"), { shiftKey: true });

		expect(recorded).toEqual([{ path: "src/main.ts", lines: [1, 2, 3, 4] }]);
	});

	describe("from the C key", () => {
		it("opens on the selection", async () => {
			const { recorded, record } = lineRecorder();
			render(FullFileView, {
				props: fullFileProps({ oncommentfullfile: record }),
				context: clockContext(),
			});
			await fireEvent.click(numberOf("added one"));

			await fireEvent.keyDown(window, { key: "c" });

			expect(recorded).toEqual([{ path: "src/main.ts", lines: [1] }]);
		});

		it("opens on nothing while the view is hidden", async () => {
			const { recorded, record } = lineRecorder();
			render(FullFileView, {
				props: fullFileProps({ oncommentfullfile: record, keysActive: false }),
				context: clockContext(),
			});
			await fireEvent.click(numberOf("added one"));

			await fireEvent.keyDown(window, { key: "c" });

			expect(recorded).toEqual([]);
		});

		it("opens on nothing without a selection", async () => {
			const { recorded, record } = lineRecorder();
			render(FullFileView, {
				props: fullFileProps({ oncommentfullfile: record }),
				context: clockContext(),
			});

			await fireEvent.keyDown(window, { key: "c" });

			expect(recorded).toEqual([]);
		});

		it("waits for the release while a press is still dragging", async () => {
			const { recorded, record } = lineRecorder();
			render(FullFileView, {
				props: fullFileProps({ oncommentfullfile: record }),
				context: clockContext(),
			});
			await fireEvent.mouseDown(numberOf("added one"));

			await fireEvent.keyDown(window, { key: "c" });

			expect(recorded).toEqual([]);
		});
	});
});
