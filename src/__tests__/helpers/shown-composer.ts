import { fireEvent, render, screen } from "@testing-library/svelte";
import type { ComponentProps } from "svelte";
import { FakeScheduler } from "../../../tests/app/fakes/scheduler.js";
import CommentComposer from "../../components/diff/CommentComposer.svelte";
import type { Draft, FileLines } from "../../lib/command-replies.js";
import {
	type ReviewComposerCapture,
	ReviewComposerSession,
} from "../../lib/review/review-composer.svelte.js";
import { PATH } from "./changed-file.js";
import { clockContext } from "./clock-context.js";
import { press } from "./press-button.js";
import { repliesShown } from "./replies-shown.js";
import { RepositoryReadHost } from "./repository-read-host.js";

type ComposerProps = ComponentProps<typeof CommentComposer>;

/** A backend holding no draft that takes every comment and draft it is sent. */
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

/** What a comment on the new file's lines `first` to `last` is about. */
export function linesTaken(first: number, last = first): ReviewComposerCapture {
	return {
		lines: fileLines(first, last),
		cachedExcerpt: "+added one\n+added two",
		wholeFile: false,
	};
}

/** What a comment on the whole of a three-line file is about. */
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

/** `PATH` as a commit has it. */
export const COMMITTED = {
	context: "normal",
	kind: "commit",
	commitOid: "abc123",
	filePath: PATH,
} as const;

/** What the backend keeps of `text` left unsent on what `captured` holds. */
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

/** What the backend is sent of a comment on what `captured` holds. */
export function threadOn({ lines, ...captured }: ReviewComposerCapture) {
	return {
		...captured,
		anchor: { commit_oid: COMMITTED.commitOid, ...lines },
	};
}

/** The composer for a comment on lines 11 and 12 of a commit's `PATH`, save what a test
 *  names, and how often it asked to close. */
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
			composerSession: new ReviewComposerSession(),
			onclose: () => {
				this.closes += 1;
			},
			extendable: false,
			placement: "row",
			canSubmit: true,
			originatingReviewId: null,
			activeReviewId: null,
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

	/** Presses Enter in the field, with whatever `modifier` is held. */
	async pressEnter(modifier: KeyboardEventInit = {}): Promise<void> {
		await fireEvent.keyDown(this.field, { key: "Enter", ...modifier });
		await repliesShown();
	}

	/** Writes `text` and sends it at once. */
	async submit(text: string): Promise<void> {
		await this.write(text);
		await press("Add comment");
	}

	/** Lets the pause after which the draft is saved pass. */
	async pauseTyping(): Promise<void> {
		this.#scheduler.flush();
		await repliesShown();
	}

	async given(props: Partial<ComposerProps>): Promise<void> {
		await this.#view.rerender(props);
	}

	/** Takes the composer off the page, as a diff that draws other rows does. */
	leave(): void {
		this.#view.unmount();
	}

	/** Puts it back over the same draft. */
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
