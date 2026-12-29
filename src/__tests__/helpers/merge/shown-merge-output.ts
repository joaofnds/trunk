import { render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import MergeOutput from "../../../components/merge/MergeOutput.svelte";
import type { MergedSpan } from "../../../lib/command-replies.js";
import { pathKey } from "../../../lib/files/file-status.js";
import { clockContext } from "../clock-context.js";
import { repliesShown } from "../replies-shown.js";
import type { RepositoryReadHost } from "../repository-read-host.js";

type OutputProps = Partial<ComponentProps<typeof MergeOutput>>;

export class ShownMergeOutput {
	readonly edits: string[] = [];
	readonly #scheduler = new FakeScheduler();
	readonly #view;

	private constructor(props: OutputProps) {
		this.#view = render(MergeOutput, {
			props: {
				filePath: pathKey("notes.txt"),
				text: "",
				readonly: false,
				wordWrap: false,
				showInvisibles: false,
				wrapColumns: 0,
				chooser: null,
				element: undefined,
				sources: null,
				seams: [],
				lineHeight: 18,
				ontype: ({ value }) => this.edits.push(value),
				onscroll: () => {},
				...props,
			},
			context: clockContext(this.#scheduler),
		});
	}

	static async show(props: OutputProps): Promise<ShownMergeOutput> {
		const output = new ShownMergeOutput(props);
		await repliesShown();

		return output;
	}

	get area(): HTMLTextAreaElement {
		return screen.getByRole("textbox", { name: "Merge output" });
	}

	get painted(): HTMLPreElement {
		const painted = this.#view.container.querySelector("pre");
		if (!painted) throw new Error("the output paints no text");

		return painted;
	}

	get paintedText(): string {
		return this.painted.textContent?.replace(/\u200b$/, "") ?? "";
	}

	get lines(): HTMLElement[] {
		return screen.queryAllByTestId("output-line");
	}

	get seams(): { region: number; top: string }[] {
		return Array.from(
			this.#view.container.querySelectorAll<HTMLElement>("[data-seam]"),
		).map((seam) => ({
			region: Number(seam.dataset.seam),
			top: seam.style.top,
		}));
	}

	get glyphs(): (string | null)[] {
		return Array.from(this.painted.querySelectorAll("[data-glyph]")).map(
			(mark) => mark.getAttribute("data-glyph"),
		);
	}

	inSyntax(name: string): (string | null)[] {
		return Array.from(this.painted.querySelectorAll(`.syn-${name}`)).map(
			(span) => span.textContent,
		);
	}

	async given(props: OutputProps): Promise<void> {
		await this.#view.rerender(props);
		await repliesShown();
	}

	async pause(): Promise<void> {
		this.#scheduler.flush();
		await repliesShown();
	}
}

export function syntaxSpan(name: string, start: number, end: number) {
	return { start, end, syntax_class: `syn-${name}`, emphasized: false };
}

export function insetOf(element: Element): string[] {
	return Array.from(element.classList)
		.filter((name) => /^p[xytrbl]?-/.test(name))
		.sort();
}

export const answerHighlights = (
	host: RepositoryReadHost,
	lines: Record<number, readonly MergedSpan[]>,
) => host.seedResponse("highlight_merge_output", lines);

export const edited = "<tag> & 🧭";

export async function editedBeforeTheAnswer(host: RepositoryReadHost) {
	const first = host.holdNextReply("highlight_merge_output");
	answerHighlights(host, { 1: [syntaxSpan("string", 0, edited.length)] });
	const output = await ShownMergeOutput.show({
		filePath: pathKey("theme.ts"),
		text: "old",
	});
	await output.given({ text: edited });
	first.release({ 1: [syntaxSpan("keyword", 0, 3)] });
	await repliesShown();

	return output;
}
