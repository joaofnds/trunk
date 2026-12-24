import { untrack } from "svelte";
import type { Detection } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { DiffSides } from "../files/diff-sides.js";
import { BlameColumn } from "../history/blame-column.svelte.js";
import { GitLineAuthors } from "../history/line-author.js";
import { LineCredit } from "../history/line-credit.svelte.js";
import { RememberedLineAuthors } from "../history/remembered-line-authors.js";
import { UnstagedChanges } from "../staging/unstaged-changes.svelte.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";

/** How many versions of files keep who wrote their lines, for a reader
 *  returning to one. */
const VERSIONS_KEPT = 20;

const NO_FILES: readonly FileDiff[] = [];

interface DiffAuthorsView {
	preferences(): DiffPreferences;
	repoPath(): string;
	kind(): PanelDiffKind;
	/** What the diff is of, as one value. */
	subject(): string;
	/** The files as they were loaded. */
	files(): readonly FileDiff[];
	/** The file on show, or undefined when the diff shows several. */
	selected(): FileDiff | undefined;
	sides(): DiffSides;
	/** Whether the diff leads to the change that last touched a line, which is
	 *  what crediting one is for. */
	showsChanges(): boolean;
	/** The commit HEAD names. */
	headCommit(): string | null;
	/** Moves with every write to the repository. */
	refreshToken(): number;
}

/**
 * Who last changed the lines a diff shows: the credit of the line the reader is
 * on, and the blame column. Construct during component initialisation.
 *
 * What it reads of the view goes through deriveds, since a host that hands its
 * props through one object signals all of them when any moves, and a derived
 * passes a change on only when its value changed.
 */
export class DiffAuthors {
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

	/** The credit of the line the reader is on, or null where the diff credits
	 *  none. */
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

	/** The blame column, or null where the diff offers none. */
	readonly blame = $derived.by(() => {
		if (!this.#showsChanges) return null;

		return new BlameColumn({
			authors: this.#authors,
			sides: () => this.view.sides(),
			ignoreWhitespace: () => this.view.preferences().ignoreWhitespace,
		});
	});

	/** The file the blame column credits: the one on show, or, where the diff
	 *  shows several, the one holding the line the reader chose. */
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

	get detection(): Detection {
		return this.#detection;
	}

	changeDetection(detection: Detection): void {
		this.view.preferences().changeBlameDetection(this.#repo, detection);
	}

	/** Reads the blame column again after it failed, without the ignore lists
	 *  where git refused one. */
	retryBlame(): void {
		const { blame } = this;
		if (blame?.status.kind === "failed" && blame.status.listRefused)
			this.#leaveListsOut();
		else if (blame?.file) void blame.open(blame.file);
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

	/** The column is one choice for every diff, so the toolbar of any other can
	 *  open or close it here. */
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

	/** The credit answers the first line the reader points at as soon as they
	 *  do, so the file is read before they get there. */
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
