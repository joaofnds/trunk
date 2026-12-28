import { flushSync, untrack } from "svelte";
import type { Attachment } from "svelte/attachments";
import { UNIT } from "../chrome-heights.js";
import type { ComposerPlace } from "../review/composer-place.js";
import type { DiffListHandle } from "./diff-list-handle.js";
import type { DiffRow } from "./diff-rows.js";

const HEIGHT_BEFORE_IT_IS_DRAWN = 41 * UNIT;

interface ComposerRowDeps {
	readonly composer: () => ComposerPlace | null;
	readonly list: () => DiffListHandle | null;
	readonly rows: () => readonly DiffRow[];
}

/** The row a comment is written in, as tall as its text makes it. Construct
 *  during component initialisation. */
export class ComposerRow {
	#height = $state(HEIGHT_BEFORE_IT_IS_DRAWN);
	/** It names the place rather than holding the object, which is rebuilt
	 *  whenever its owner re-derives, so a reader who scrolled away from an
	 *  open composer is not pulled back. */
	#revealed: string | null = null;

	constructor(private readonly deps: ComposerRowDeps) {
		$effect(() => this.#revealOpened());
	}

	get height(): number {
		return this.#height;
	}

	readonly measure: Attachment<HTMLElement> = (row) => {
		const observer = new ResizeObserver((entries) => {
			const box = entries.at(-1)?.borderBoxSize[0];
			if (box) this.#resized(row, box.blockSize);
		});
		observer.observe(row, { box: "border-box" });

		return () => observer.disconnect();
	};

	#resized(row: HTMLElement, height: number): void {
		const grew = height > this.#height;
		flushSync(() => {
			this.#height = height;
		});

		if (grew && row.contains(document.activeElement)) this.#reveal();
	}

	#revealOpened(): void {
		const place = this.deps.composer();
		const list = this.deps.list();
		if (!place) {
			this.#revealed = null;
			return;
		}

		if (!list?.isReady()) return;

		const key = `${place.path}:${place.side}:${place.endLine}:${place.wholeFile}`;
		if (key === this.#revealed) return;

		this.#revealed = key;
		untrack(() => this.#reveal());
	}

	#reveal(): void {
		const index = this.deps.rows().findIndex((row) => row.kind === "composer");
		if (index >= 0) this.deps.list()?.revealIndex(index);
	}
}
