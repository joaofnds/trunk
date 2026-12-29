import type {
	Detection,
	DiffRequestOptions,
	IgnoreLists,
} from "../command-arguments.js";
import { failureReport, showFailure } from "../error-report.js";
import type { ContentMode, RenderMode } from "../files/diff-modes.js";
import { PLAIN_DETECTION } from "../history/blame-options.js";
import {
	readBlameDetections,
	saveBlameDetection,
} from "../history/saved-blame-detections.js";
import { LoadedPreference } from "../settings/loaded-preference.svelte.js";
import { preference } from "../settings/preferences.js";
import { savedBoolean, savedOption } from "../settings/saved-values.js";
import { layoutModePreference } from "./diff-mode-preferences.js";

const NAME = "diff settings";
const LINES_IN_A_FILE = 0xffff_ffff;
const DEFAULT_CONTEXT_LINES = 3;

const renderModePreference = preference(
	"render_mode",
	(saved) => savedOption<RenderMode>(saved, ["source", "rendered"]) ?? "source",
);
const contextLinesPreference = preference("diff_context_lines", (saved) =>
	typeof saved === "number" &&
	Number.isInteger(saved) &&
	saved >= 0 &&
	saved <= LINES_IN_A_FILE
		? saved
		: DEFAULT_CONTEXT_LINES,
);
const ignoreWhitespacePreference = preference(
	"diff_ignore_whitespace",
	(saved) => savedBoolean(saved, { fallback: false }),
);
const showInvisiblesPreference = preference("diff_show_invisibles", (saved) =>
	savedBoolean(saved, { fallback: false }),
);
const wordWrapPreference = preference("diff_word_wrap", (saved) =>
	savedBoolean(saved, { fallback: false }),
);
const lineCreditPreference = preference("diff_line_credit", (saved) =>
	savedBoolean(saved, { fallback: true }),
);

export class DiffPreferences {
	readonly layoutMode = new LoadedPreference(layoutModePreference, NAME);
	readonly renderMode = new LoadedPreference(renderModePreference, NAME);
	readonly contextLines = new LoadedPreference(contextLinesPreference, NAME);
	readonly ignoreWhitespace = new LoadedPreference(
		ignoreWhitespacePreference,
		NAME,
	);
	readonly showInvisibles = new LoadedPreference(
		showInvisiblesPreference,
		NAME,
	);
	readonly wordWrap = new LoadedPreference(wordWrapPreference, NAME);
	readonly lineCredit = new LoadedPreference(lineCreditPreference, NAME);
	#blameDetections = $state.raw<Readonly<Record<string, Detection>>>({});
	#listsLeftOut = $state.raw<ReadonlySet<string>>(new Set());
	#blameColumn = $state(false);

	static async load(): Promise<DiffPreferences> {
		const preferences = new DiffPreferences();
		await Promise.all([
			preferences.layoutMode.load(),
			preferences.renderMode.load(),
			preferences.contextLines.load(),
			preferences.ignoreWhitespace.load(),
			preferences.showInvisibles.load(),
			preferences.wordWrap.load(),
			preferences.lineCredit.load(),
			preferences.#loadBlameDetections(),
		]);

		return preferences;
	}

	/** Off at every launch, since each file shown with it costs a read of its
	 *  blame. */
	get blameColumn(): boolean {
		return this.#blameColumn;
	}

	blameDetection(repoPath: string): Detection {
		return this.#blameDetections[repoPath] ?? PLAIN_DETECTION;
	}

	/** On at every launch, since the reader leaves out only a list git could not
	 *  read, which the repository may have mended by then. */
	ignoreLists(repoPath: string): IgnoreLists {
		return this.#listsLeftOut.has(repoPath) ? "leftOut" : "applied";
	}

	requestOptions(contentMode: ContentMode): DiffRequestOptions {
		return {
			contextLines: this.contextLines.value,
			ignoreWhitespace: this.ignoreWhitespace.value,
			showFullFile: contentMode === "full",
		};
	}

	setBlameColumn(shown: boolean): void {
		this.#blameColumn = shown;
	}

	changeBlameDetection(repoPath: string, detection: Detection): void {
		this.#blameDetections = {
			...this.#blameDetections,
			[repoPath]: detection,
		};
		saveBlameDetection(repoPath, detection).catch((error) =>
			showFailure(failureReport(`Could not save ${NAME}`, error), error),
		);
	}

	leaveIgnoreListsOut(repoPath: string): void {
		this.#listsLeftOut = new Set([...this.#listsLeftOut, repoPath]);
	}

	async #loadBlameDetections(): Promise<void> {
		try {
			this.#blameDetections = await readBlameDetections();
		} catch (error) {
			showFailure(failureReport(`Could not load ${NAME}`, error), error);
		}
	}
}
