import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { FakeScheduler } from "../../../../tests/app/fakes/scheduler.js";
import CommentComposer from "../../../components/diff/CommentComposer.svelte";
import type { Draft, FileLines } from "../../../lib/command-replies.js";
import type { ReviewComposerCapture } from "../../../lib/review/composer-target.js";
import { ReviewComposerSession } from "../../../lib/review/review-composer.svelte.js";
import { PATH } from "../changed-file.js";
import { clockContext } from "../clock-context.js";
import { press } from "../press-button.js";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import { shownAtOnce } from "../review/shown-at-once.js";

type ComposerProps = ComponentProps<typeof CommentComposer>;

export function composerHost(): RepositoryReadHost {
	const host = RepositoryReadHost.untilTestEnds();
	host.accepts(
		"get_draft",
		"save_draft",
		"delete_draft",
		"add_thread",
		"add_current_file_thread",
	);

	return host;
}

export function linesTaken(first: number, last = first): ReviewComposerCapture {
	return {
		lines: fileLines(first, last),
		cachedExcerpt: "+added one\n+added two",
		wholeFile: false,
	};
}

export function wholeFileTaken(): ReviewComposerCapture {
	return { lines: fileLines(1, 3), cachedExcerpt: "", wholeFile: true };
}

function fileLines(first: number, last: number): FileLines {
	return {
		file_path: PATH,
		source: "Diff",
		side: "New",
		start_line: first,
		end_line: last,
	};
}

export const COMMITTED = {
	context: "normal",
	kind: "commit",
	commitOid: "abc123",
	filePath: PATH,
} as const;

export function draftOn(
	{ lines, wholeFile }: ReviewComposerCapture,
	text: string,
): Draft {
	return {
		text,
		commit_oid: COMMITTED.commitOid,
		lines,
		whole_file: wholeFile,
	};
}

export function threadOn({ lines, ...captured }: ReviewComposerCapture) {
	return {
		...captured,
		anchor: { commit_oid: COMMITTED.commitOid, ...lines },
	};
}

export class ShownComposer {
	closes = 0;
	readonly #scheduler = new FakeScheduler();
	readonly #props: ComposerProps;
	#view: ReturnType<typeof render>;

	private constructor(overrides: Partial<ComposerProps>) {
		this.#props = {
			target: COMMITTED,
			captured: linesTaken(11, 12),
			repoPath: "/repo",
			composerSession: new ReviewComposerSession(shownAtOnce),
			onclose: () => {
				this.closes += 1;
			},
			extendable: false,
			placement: "row",
			canSubmit: true,
			activeReview: null,
			...overrides,
		};
		this.#view = this.#mount();
	}

	static async show(
		overrides: Partial<ComposerProps> = {},
	): Promise<ShownComposer> {
		const composer = new ShownComposer(overrides);
		await repliesShown();

		return composer;
	}

	get field(): HTMLTextAreaElement {
		return screen.getByRole("textbox");
	}

	async write(text: string): Promise<void> {
		await fireEvent.input(this.field, { target: { value: text } });
	}

	async pressEnter(modifier: KeyboardEventInit = {}): Promise<void> {
		await fireEvent.keyDown(this.field, { key: "Enter", ...modifier });
		await repliesShown();
	}

	async pressEscape(): Promise<void> {
		await fireEvent.keyDown(this.field, { key: "Escape" });
		await repliesShown();
	}

	async submit(text: string): Promise<void> {
		await this.write(text);
		await press("Add Comment");
	}

	async pauseTyping(): Promise<void> {
		this.#scheduler.flush();
		await repliesShown();
	}

	async given(props: Partial<ComposerProps>): Promise<void> {
		await this.#view.rerender(props);
	}

	leave(): void {
		this.#view.unmount();
	}

	async comeBack(): Promise<void> {
		this.#view = this.#mount();
		await repliesShown();
	}

	#mount(): ReturnType<typeof render> {
		return render(CommentComposer, {
			props: this.#props,
			context: clockContext(this.#scheduler),
		});
	}
}
