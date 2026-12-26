import type {
	Anchor,
	ContentPin,
	Thread,
	ThreadState,
} from "../../lib/command-replies.js";
import { aMarkup } from "./markup.js";
import { FIXTURE_REVIEW_ID } from "./review-fixture.js";
import { aThreadId } from "./review-ids.js";

/** Where the backend lets a person move a thread in each state. */
const OPEN_TO_A_PERSON: Record<ThreadState, readonly ThreadState[]> = {
	open: ["done", "dismissed"],
	addressed: ["done", "dismissed", "open"],
	done: ["open"],
	dismissed: ["open"],
};

/** Builds a Thread the backend could send, and never changes once made. */
export class ThreadBuilder {
	readonly #overrides: Partial<Thread>;

	constructor(overrides: Partial<Thread> = {}) {
		this.#overrides = overrides;
	}

	with(overrides: Partial<Thread>): ThreadBuilder {
		return new ThreadBuilder({ ...this.#overrides, ...overrides });
	}

	/** Anchored to lines of a diff, on one line unless `end_line` says otherwise. */
	onLines(anchor: Partial<Anchor> = {}): ThreadBuilder {
		const start = anchor.start_line ?? 1;

		return this.with({
			anchor: {
				commit_oid: "abc123",
				file_path: "src/main.ts",
				source: "Diff",
				side: "New",
				start_line: start,
				end_line: start,
				...anchor,
			},
		});
	}

	/** Pinned to a file's own content, and still found on the lines it was left on. */
	pinnedTo(pin: Partial<ContentPin> = {}): ThreadBuilder {
		const start = pin.start_line ?? 1;

		return this.with({
			content_pin: {
				file_path: "src/main.ts",
				block: "pinned block",
				ordinal: 0,
				start_line: start,
				end_line: start,
				...pin,
			},
			resolved_start_line: start,
		});
	}

	build(): Thread {
		const { state = "open", text = "" } = this.#overrides;

		return {
			id: aThreadId("thread-1"),
			review_id: FIXTURE_REVIEW_ID,
			text,
			text_html: aMarkup(text),
			anchor: null,
			cached_excerpt: null,
			excerpt_spans: [],
			commit_oid: null,
			content_pin: null,
			resolved_start_line: null,
			state,
			stale: false,
			channel: "human",
			pending: false,
			whole_file: false,
			batch_held: false,
			allowed_transitions: OPEN_TO_A_PERSON[state],
			replies: [],
			history: [],
			follows: [],
			created_at: 0,
			...this.#overrides,
		};
	}
}
