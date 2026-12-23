import type {
	Detection,
	DiffRequestOptions,
	IgnoreLists,
} from "../command-arguments.js";
import { PLAIN_DETECTION, storedDetections } from "../history/blame-options.js";
import {
	type Preference,
	preference,
	readPreference,
	savePreference,
} from "../settings/preferences.js";
import { savedBoolean, savedOption } from "../settings/saved-values.js";
import { showToast } from "../toast.svelte.js";
import type { ContentMode, LayoutMode, RenderMode } from "../types.js";
import { layoutModePreference } from "./diff-mode-preferences.js";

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

const LINES_IN_A_FILE = 0xffff_ffff;
const BLAME_OPTIONS_KEY = "blame_options";

// The rendered view starts off, since a reader opens a diff to see its lines.
const renderModePreference = preference(
	"render_mode",
	(saved) =>
		savedOption<RenderMode>(saved, ["source", "rendered"]) ??
		DEFAULT_SETTINGS.renderMode,
);
const contextLinesPreference = preference("diff_context_lines", (saved) =>
	typeof saved === "number" &&
	Number.isInteger(saved) &&
	saved >= 0 &&
	saved <= LINES_IN_A_FILE
		? saved
		: DEFAULT_SETTINGS.contextLines,
);
const ignoreWhitespacePreference = preference(
	"diff_ignore_whitespace",
	(saved) => savedBoolean(saved, DEFAULT_SETTINGS.ignoreWhitespace),
);
const showInvisiblesPreference = preference("diff_show_invisibles", (saved) =>
	savedBoolean(saved, DEFAULT_SETTINGS.showInvisibles),
);
const wordWrapPreference = preference("diff_word_wrap", (saved) =>
	savedBoolean(saved, DEFAULT_SETTINGS.wordWrap),
);
const lineCreditPreference = preference("diff_line_credit", (saved) =>
	savedBoolean(saved, DEFAULT_SETTINGS.lineCredit),
);
/** What blame looks past in each repository, beside which another version may
 *  keep more of its options. */
const blameDetectionsPreference: Preference<
	Readonly<Record<string, Detection>>
> = {
	read: async () => storedDetections(await readPreference(BLAME_OPTIONS_KEY)),
	save: (detections) =>
		savePreference(
			BLAME_OPTIONS_KEY,
			Object.fromEntries(
				Object.entries(detections).map(([repoPath, detection]) => [
					repoPath,
					{ detection },
				]),
			),
		),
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
				layoutModePreference.read(),
				renderModePreference.read(),
				contextLinesPreference.read(),
				ignoreWhitespacePreference.read(),
				showInvisiblesPreference.read(),
				wordWrapPreference.read(),
				lineCreditPreference.read(),
				blameDetectionsPreference.read(),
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
		save(layoutModePreference.save(mode));
	}

	changeRenderMode(mode: RenderMode): void {
		this.#renderMode = mode;
		save(renderModePreference.save(mode));
	}

	changeIgnoreWhitespace(ignore: boolean): void {
		this.#ignoreWhitespace = ignore;
		save(ignoreWhitespacePreference.save(ignore));
	}

	changeShowInvisibles(show: boolean): void {
		this.#showInvisibles = show;
		save(showInvisiblesPreference.save(show));
	}

	changeWordWrap(wrap: boolean): void {
		this.#wordWrap = wrap;
		save(wordWrapPreference.save(wrap));
	}

	changeLineCredit(shown: boolean): void {
		this.#lineCredit = shown;
		save(lineCreditPreference.save(shown));
	}

	changeBlameColumn(shown: boolean): void {
		this.#blameColumn = shown;
	}

	changeBlameDetection(repoPath: string, detection: Detection): void {
		this.#blameDetections = {
			...this.#blameDetections,
			[repoPath]: detection,
		};
		save(blameDetectionsPreference.save(this.#blameDetections));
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
