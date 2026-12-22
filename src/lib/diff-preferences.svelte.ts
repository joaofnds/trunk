import { PLAIN_DETECTION } from "./blame-options.js";
import type { Detection, IgnoreLists } from "./line-author.js";
import {
	getBlameDetections,
	getDiffContextLines,
	getDiffIgnoreWhitespace,
	getDiffLayoutMode,
	getDiffLineCredit,
	getDiffShowInvisibles,
	getDiffWordWrap,
	getRenderMode,
	setBlameDetections,
	setDiffIgnoreWhitespace,
	setDiffLayoutMode,
	setDiffLineCredit,
	setDiffShowInvisibles,
	setDiffWordWrap,
	setRenderMode,
} from "./store.js";
import { showToast } from "./toast.svelte.js";
import type {
	ContentMode,
	DiffRequestOptions,
	LayoutMode,
	RenderMode,
} from "./types.js";

export interface DiffSettings {
	readonly layoutMode: LayoutMode;
	readonly renderMode: RenderMode;
	readonly contextLines: number;
	readonly ignoreWhitespace: boolean;
	readonly showInvisibles: boolean;
	readonly wordWrap: boolean;
	/** Whether choosing a line of code shows who last changed it. */
	readonly lineCredit: boolean;
	/** What blame looks past in each repository the reader set it in. */
	readonly blameDetections: Readonly<Record<string, Detection>>;
}

const DEFAULT_SETTINGS: DiffSettings = {
	layoutMode: "inline",
	renderMode: "source",
	contextLines: 3,
	ignoreWhitespace: false,
	showInvisibles: false,
	wordWrap: false,
	lineCredit: true,
	blameDetections: {},
};

/**
 * How diffs are shown, one set for the whole app: a setting changed in any
 * tab's diff holds in every open tab at once, and is saved for the next launch.
 */
export class DiffPreferences {
	#layoutMode = $state(DEFAULT_SETTINGS.layoutMode);
	#renderMode = $state(DEFAULT_SETTINGS.renderMode);
	#contextLines = $state(DEFAULT_SETTINGS.contextLines);
	#ignoreWhitespace = $state(DEFAULT_SETTINGS.ignoreWhitespace);
	#showInvisibles = $state(DEFAULT_SETTINGS.showInvisibles);
	#wordWrap = $state(DEFAULT_SETTINGS.wordWrap);
	#lineCredit = $state(DEFAULT_SETTINGS.lineCredit);
	#blameDetections = $state.raw(DEFAULT_SETTINGS.blameDetections);
	#listsLeftOut = $state.raw<ReadonlySet<string>>(new Set());
	#blameColumn = $state(false);

	constructor(settings: DiffSettings) {
		this.#layoutMode = settings.layoutMode;
		this.#renderMode = settings.renderMode;
		this.#contextLines = settings.contextLines;
		this.#ignoreWhitespace = settings.ignoreWhitespace;
		this.#showInvisibles = settings.showInvisibles;
		this.#wordWrap = settings.wordWrap;
		this.#lineCredit = settings.lineCredit;
		this.#blameDetections = settings.blameDetections;
	}

	static defaults(): DiffPreferences {
		return new DiffPreferences(DEFAULT_SETTINGS);
	}

	/** The saved settings. A store that cannot be read gives the defaults, and
	 *  the user is told, since their settings then appear to have reset. */
	static async load(): Promise<DiffPreferences> {
		try {
			const [
				layoutMode,
				renderMode,
				contextLines,
				ignoreWhitespace,
				showInvisibles,
				wordWrap,
				lineCredit,
				blameDetections,
			] = await Promise.all([
				getDiffLayoutMode(),
				getRenderMode(),
				getDiffContextLines(),
				getDiffIgnoreWhitespace(),
				getDiffShowInvisibles(),
				getDiffWordWrap(),
				getDiffLineCredit(),
				getBlameDetections(),
			]);

			return new DiffPreferences({
				layoutMode,
				renderMode,
				contextLines,
				ignoreWhitespace,
				showInvisibles,
				wordWrap,
				lineCredit,
				blameDetections,
			});
		} catch {
			showToast("Could not load diff settings", "error");
			return DiffPreferences.defaults();
		}
	}

	get layoutMode(): LayoutMode {
		return this.#layoutMode;
	}

	get renderMode(): RenderMode {
		return this.#renderMode;
	}

	get contextLines(): number {
		return this.#contextLines;
	}

	get ignoreWhitespace(): boolean {
		return this.#ignoreWhitespace;
	}

	get showInvisibles(): boolean {
		return this.#showInvisibles;
	}

	get wordWrap(): boolean {
		return this.#wordWrap;
	}

	get lineCredit(): boolean {
		return this.#lineCredit;
	}

	/** Whether diffs show who last changed each line. It starts off at every
	 *  launch, since each file shown with it costs a read of its blame. */
	get blameColumn(): boolean {
		return this.#blameColumn;
	}

	/** What blame looks past in the repository at `repoPath`. */
	blameDetection(repoPath: string): Detection {
		return this.#blameDetections[repoPath] ?? PLAIN_DETECTION;
	}

	/** Whether blame applies the ignore lists of the repository at `repoPath`. It
	 *  does at every launch, since the reader leaves out only a list git could not
	 *  read, which the repository may have mended by then. */
	ignoreLists(repoPath: string): IgnoreLists {
		return this.#listsLeftOut.has(repoPath) ? "leftOut" : "applied";
	}

	/** The options a diff read for `contentMode` is made with. */
	requestOptions(contentMode: ContentMode): DiffRequestOptions {
		return {
			contextLines: this.#contextLines,
			ignoreWhitespace: this.#ignoreWhitespace,
			showFullFile: contentMode === "full",
		};
	}

	changeLayoutMode(mode: LayoutMode): void {
		this.#layoutMode = mode;
		save(setDiffLayoutMode(mode));
	}

	changeRenderMode(mode: RenderMode): void {
		this.#renderMode = mode;
		save(setRenderMode(mode));
	}

	changeIgnoreWhitespace(ignore: boolean): void {
		this.#ignoreWhitespace = ignore;
		save(setDiffIgnoreWhitespace(ignore));
	}

	changeShowInvisibles(show: boolean): void {
		this.#showInvisibles = show;
		save(setDiffShowInvisibles(show));
	}

	changeWordWrap(wrap: boolean): void {
		this.#wordWrap = wrap;
		save(setDiffWordWrap(wrap));
	}

	changeLineCredit(shown: boolean): void {
		this.#lineCredit = shown;
		save(setDiffLineCredit(shown));
	}

	changeBlameColumn(shown: boolean): void {
		this.#blameColumn = shown;
	}

	changeBlameDetection(repoPath: string, detection: Detection): void {
		this.#blameDetections = {
			...this.#blameDetections,
			[repoPath]: detection,
		};
		save(setBlameDetections(this.#blameDetections));
	}

	leaveIgnoreListsOut(repoPath: string): void {
		this.#listsLeftOut = new Set([...this.#listsLeftOut, repoPath]);
	}
}

/** A setting that cannot be saved still holds for this session, and the user
 *  is told it will not survive a relaunch. */
function save(write: Promise<void>): void {
	write.catch(() => showToast("Could not save diff settings", "error"));
}
