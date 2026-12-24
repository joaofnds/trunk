import { untrack } from "svelte";
import type { Detection } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { DiffSides } from "../files/diff-sides.js";
import { BlameColumn } from "../history/blame-column.svelte.js";
import { GitLineAuthors, type LineAuthor } from "../history/line-author.js";
import { LineCredit } from "../history/line-credit.svelte.js";
import { RememberedLineAuthors } from "../history/remembered-line-authors.js";
import { UnstagedChanges } from "../staging/unstaged-changes.svelte.js";
import type { ShownAuthors } from "./diff-layout.svelte.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";

const VERSIONS_KEPT = 20;

const NO_FILES: readonly FileDiff[] = [];

interface DiffAuthorsView {
	preferences(): DiffPreferences;
	repoPath(): string;
	kind(): PanelDiffKind;
	subject(): string;
	files(): readonly FileDiff[];
	selected(): FileDiff | undefined;
	sides(): DiffSides;
	showsChanges(): boolean;
	headCommit(): string | null;
	refreshToken(): number;
	open(author: LineAuthor): void;
	openBefore(): ((author: LineAuthor) => void) | undefined;
}

/** What it reads of the view goes through deriveds, since a host that hands
 *  its props through one object signals all of them when any moves, and a
 *  derived passes a change on only when its value changed. */
export class DiffAuthors implements ShownAuthors {
	readonly #repo = $derived.by(() => this.view.repoPath());
	readonly #showsChanges = $derived.by(() => this.view.showsChanges());
	readonly #subject = $derived.by(() => this.view.subject());
	readonly #refreshes = $derived.by(() => this.view.refreshToken());
	/** A commit moves what the index held into HEAD while the diff stays the
	 *  same. A commit's own diff reads no local version. */
	readonly #localHead = $derived.by(() =>
		this.view.kind() === "commit" ? null : this.view.headCommit(),
	);
	readonly #wholeFiles = $derived.by(() =>
		this.view.kind() === "current_file" ? this.view.files() : NO_FILES,
	);
	readonly #detection = $derived.by(() =>
		this.view.preferences().blameDetection(this.#repo),
	);
	readonly #ignoreLists = $derived.by(() =>
		this.view.preferences().ignoreLists(this.#repo),
	);
	readonly #authors = $derived(
		new RememberedLineAuthors(
			new GitLineAuthors(this.#repo, () => ({
				ignoreLists: this.#ignoreLists,
				detection: this.#detection,
			})),
			VERSIONS_KEPT,
		),
	);

	readonly credit = $derived.by(() => {
		if (!this.#showsChanges) return null;

		return new LineCredit({
			authors: this.#authors,
			enabled: () => this.view.preferences().lineCredit,
			sides: () => this.view.sides(),
			ignoreWhitespace: () => this.view.preferences().ignoreWhitespace,
			capacity: VERSIONS_KEPT,
			leaveListsOut: () => this.#leaveListsOut(),
		});
	});

	readonly blame = $derived.by(() => {
		if (!this.#showsChanges) return null;

		return new BlameColumn({
			authors: this.#authors,
			sides: () => this.view.sides(),
			ignoreWhitespace: () => this.view.preferences().ignoreWhitespace,
		});
	});

	readonly #blamedFile = $derived.by(
		() => this.view.selected() ?? this.credit?.chosenLine?.file,
	);

	readonly #unstaged: UnstagedChanges;

	/** A file shown whole waits for its unstaged change, since it is read again
	 *  once that is known. */
	readonly #fileToReadAhead = $derived.by(() => {
		const file = this.view.selected();
		const known =
			this.view.kind() !== "current_file" ||
			(file && this.#unstaged.all.has(file.path));

		return known ? file : undefined;
	});

	constructor(private readonly view: DiffAuthorsView) {
		this.#startOverOnNewSubject();
		this.#forgetOnReload();
		this.#unstaged = new UnstagedChanges({
			repoPath: () => this.#repo,
			files: () => this.#wholeFiles,
			readWrites: () => void this.#refreshes,
		});
		this.#rereadOnNewAuthors();
		this.#showBlameColumn();
		this.#readAhead();
	}

	get open(): (author: LineAuthor) => void {
		return this.view.open;
	}

	get openBefore(): ((author: LineAuthor) => void) | undefined {
		return this.view.openBefore();
	}

	get detection(): Detection {
		return this.#detection;
	}

	changeDetection(detection: Detection): void {
		this.view.preferences().changeBlameDetection(this.#repo, detection);
	}

	retryBlame(): void {
		const blame = this.blame;
		if (blame?.status.kind === "failed" && blame.status.listRefused) {
			this.#leaveListsOut();
		} else if (blame?.file) {
			void blame.open(blame.file);
		}
	}

	#startOverOnNewSubject(): void {
		$effect(() => {
			void this.#subject;
			untrack(() => {
				this.credit?.clear();
				this.blame?.close();
			});
		});
	}

	/** A reload can change what the index and the working tree hold under the
	 *  same diff. */
	#forgetOnReload(): void {
		$effect(() => {
			this.view.files();
			untrack(() => {
				this.#authors.forget();
				this.credit?.forget();
			});
		});
	}

	#rereadOnNewAuthors(): void {
		$effect(() => {
			this.#readWhatDecides();
			untrack(() => {
				this.#authors.forget();
				void this.credit?.reread();
			});
		});
	}

	#showBlameColumn(): void {
		$effect(() => {
			const column = this.blame;
			const file = this.view.preferences().blameColumn
				? this.#blamedFile
				: undefined;
			this.#readWhatDecides();
			untrack(() => {
				if (file) void column?.open(file);
				else column?.close();
			});
		});
	}

	#readAhead(): void {
		$effect(() => {
			const file = this.#fileToReadAhead;
			const credit = this.credit?.enabled ? this.credit : null;
			this.#readWhatDecides();
			untrack(() => {
				if (file) void credit?.readAhead(file);
			});
		});
	}

	/** Reads everything that decides who a line is credited to, so an effect
	 *  runs again when any of it changes. */
	#readWhatDecides(): void {
		void this.#detection;
		void this.#ignoreLists;
		void this.view.preferences().ignoreWhitespace;
		void this.#localHead;
		void this.#unstaged.all;
	}

	#leaveListsOut(): void {
		this.view.preferences().leaveIgnoreListsOut(this.#repo);
	}
}
