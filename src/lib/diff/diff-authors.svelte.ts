import { untrack } from "svelte";
import type { Detection } from "../command-arguments.js";
import type { FileDiff } from "../command-replies.js";
import type { PanelDiffKind } from "../files/diff-kind.js";
import type { DiffSides } from "../files/diff-sides.js";
import { fileKey } from "../files/file-status.js";
import { BlameColumn } from "../history/blame-column.svelte.js";
import { BlameSettings } from "../history/blame-settings.svelte.js";
import { GitLineAuthors, type LineAuthor } from "../history/line-author.js";
import { LineCredit } from "../history/line-credit.svelte.js";
import { RememberedLineAuthors } from "../history/remembered-line-authors.js";
import { UnstagedChange } from "../staging/unstaged-change.svelte.js";
import type { ShownAuthors } from "./diff-layout.svelte.js";
import type { DiffPreferences } from "./diff-preferences.svelte.js";
import type { DiffWorkingTree } from "./diff-working-tree.js";

const VERSIONS_KEPT = 20;

interface DiffAuthorsView {
	preferences(): DiffPreferences;
	repoPath(): string;
	kind(): PanelDiffKind;
	subject(): string;
	file(): FileDiff | null;
	sides(): DiffSides;
	showsChanges(): boolean;
	workingTree(): DiffWorkingTree | null;
	open(author: LineAuthor): void;
	openBefore(author: LineAuthor): void;
}

export type BlameControls = Pick<
	DiffAuthors,
	"blame" | "changeDetection" | "detection" | "retryBlame"
>;

/** The view is read through deriveds, since a host that hands its props through
 *  one object signals all of them when any moves, and a derived passes a change
 *  on only when its value changed. */
export class DiffAuthors implements ShownAuthors {
	readonly #repo = $derived.by(() => this.view.repoPath());
	readonly #showsChanges = $derived.by(() => this.view.showsChanges());
	readonly #subject = $derived.by(() => this.view.subject());
	readonly #treeChanges = $derived.by(
		() => this.view.workingTree()?.diskChangeCount,
	);
	readonly #writes = $derived.by(
		() => this.view.workingTree()?.repositoryWriteCount,
	);
	/** A commit's own diff reads no local version. */
	readonly #localHead = $derived.by(() =>
		this.view.kind() === "commit"
			? undefined
			: this.view.workingTree()?.headCommit,
	);
	readonly #wholeFile = $derived.by(() =>
		this.view.kind() === "current_file" ? this.view.file() : null,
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
			enabled: () => this.view.preferences().lineCredit.value,
			sides: () => this.view.sides(),
			ignoreWhitespace: () => this.view.preferences().ignoreWhitespace.value,
			capacity: VERSIONS_KEPT,
			leaveListsOut: () => this.#leaveListsOut(),
		});
	});

	readonly blame = $derived.by(() => {
		if (!this.#showsChanges) return null;

		return new BlameColumn({
			authors: this.#authors,
			sides: () => this.view.sides(),
			ignoreWhitespace: () => this.view.preferences().ignoreWhitespace.value,
		});
	});

	readonly #blamedFile = $derived.by(
		() => this.view.file() ?? this.credit?.chosenLine?.file,
	);

	readonly #showsAuthors = $derived.by(
		() =>
			this.view.file() !== null &&
			this.#showsChanges &&
			(this.view.preferences().lineCredit.value ||
				this.view.preferences().blameColumn),
	);

	readonly #unstaged: UnstagedChange;
	readonly #settings: BlameSettings;

	/** A file shown whole waits for its unstaged change, since it is read again
	 *  once that is known. */
	readonly #fileToReadAhead = $derived.by(() => {
		const file = this.view.file();
		if (file === null || this.view.kind() !== "current_file") return file;

		return this.#unstaged.last?.path === fileKey(file) ? file : null;
	});

	constructor(private readonly view: DiffAuthorsView) {
		this.#startOverOnNewSubject();
		this.#forgetOnReload();
		this.#unstaged = new UnstagedChange({
			repoPath: () => this.#repo,
			path: () => this.#wholeFile && fileKey(this.#wholeFile),
			trackWrites: () => void this.#treeChanges,
		});
		this.#rereadOnNewAuthors();
		this.#showBlameColumn();
		this.#readAhead();
		this.#settings = new BlameSettings({
			repoPath: () => this.#repo,
			wanted: () => this.#showsAuthors,
			readWrites: () => void this.#writes,
		});
	}

	get open(): (author: LineAuthor) => void {
		return this.view.open;
	}

	get openBefore(): (author: LineAuthor) => void {
		return this.view.openBefore;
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
			this.view.file();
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

			return () => credit?.stopReadingAhead();
		});
	}

	/** An effect that calls this runs again when anything that decides a line's
	 *  credit changes. */
	#readWhatDecides(): void {
		void this.#detection;
		void this.#ignoreLists;
		void this.view.preferences().ignoreWhitespace.value;
		void this.#localHead;
		void this.#unstaged.last;
		void this.#settings.moves;
	}

	#leaveListsOut(): void {
		this.view.preferences().leaveIgnoreListsOut(this.#repo);
	}
}
