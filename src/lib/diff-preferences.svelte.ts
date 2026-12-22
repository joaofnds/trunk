import { GIT_BLAME_OPTIONS } from "./blame-options.js";
import type { BlameOptions } from "./line-author.js";
import {
	getBlameOptions,
	getDiffContextLines,
	getDiffIgnoreWhitespace,
	getDiffLayoutMode,
	getDiffLineCredit,
	getDiffShowInvisibles,
	getDiffWordWrap,
	getRenderMode,
	setBlameOptions,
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
	/** The blame options of each repository the reader set them in. */
	readonly blameOptions: Readonly<Record<string, BlameOptions>>;
}

const DEFAULT_SETTINGS: DiffSettings = {
	layoutMode: "inline",
	renderMode: "source",
	contextLines: 3,
	ignoreWhitespace: false,
	showInvisibles: false,
	wordWrap: false,
	lineCredit: true,
	blameOptions: {},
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
	#blameOptions = $state.raw(DEFAULT_SETTINGS.blameOptions);
	#blameColumn = $state(false);

	constructor(settings: DiffSettings) {
		this.#layoutMode = settings.layoutMode;
		this.#renderMode = settings.renderMode;
		this.#contextLines = settings.contextLines;
		this.#ignoreWhitespace = settings.ignoreWhitespace;
		this.#showInvisibles = settings.showInvisibles;
		this.#wordWrap = settings.wordWrap;
		this.#lineCredit = settings.lineCredit;
		this.#blameOptions = settings.blameOptions;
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
				blameOptions,
			] = await Promise.all([
				getDiffLayoutMode(),
				getRenderMode(),
				getDiffContextLines(),
				getDiffIgnoreWhitespace(),
				getDiffShowInvisibles(),
				getDiffWordWrap(),
				getDiffLineCredit(),
				getBlameOptions(),
			]);

			return new DiffPreferences({
				layoutMode,
				renderMode,
				contextLines,
				ignoreWhitespace,
				showInvisibles,
				wordWrap,
				lineCredit,
				blameOptions,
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

	/** How blame reads the lines of the repository at `repoPath`. */
	blameOptions(repoPath: string): BlameOptions {
		return this.#blameOptions[repoPath] ?? GIT_BLAME_OPTIONS;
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

	changeBlameOptions(repoPath: string, options: BlameOptions): void {
		this.#blameOptions = { ...this.#blameOptions, [repoPath]: options };
		save(setBlameOptions(this.#blameOptions));
	}
}

/** A setting that cannot be saved still holds for this session, and the user
 *  is told it will not survive a relaunch. */
function save(write: Promise<void>): void {
	write.catch(() => showToast("Could not save diff settings", "error"));
}
