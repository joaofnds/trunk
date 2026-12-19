import { fileMenuPosition } from "./file-menu.js";
import type { BlameOptions, Detection, IgnoreLists } from "./line-author.js";
import {
	type CheckMenuItem,
	type MenuItem,
	nativeMenu,
	type PredefinedMenuItem,
} from "./native-menu.js";

/** The options of a repository the reader has set none in: the user's git
 *  blame in their terminal, with the lists it applies and nothing looked past. */
export const GIT_BLAME_OPTIONS: BlameOptions = {
	ignoreLists: { configured: true, root: false },
	detection: { ignoreWhitespace: false, moves: false, copies: false },
};

/** One choice the blame options menu offers, and the options it leaves. */
export interface BlameOptionEntry {
	readonly text: string;
	readonly checked: boolean;
	readonly enabled: boolean;
	readonly chosen: BlameOptions;
}

/** Each repository's options as the store holds them, any option it holds no
 *  answer for at its default. */
export function storedBlameOptions(
	stored: unknown,
): Record<string, BlameOptions> {
	if (!isRecord(stored)) return {};

	const options: Record<string, BlameOptions> = {};
	for (const [repoPath, held] of Object.entries(stored)) {
		if (isRecord(held)) options[repoPath] = optionsFrom(held);
	}

	return options;
}

/** The changes the options menu offers to look past where the reader has set
 *  `options`. Git detects moves within the file wherever it detects copies from
 *  other files, so that choice holds while copies are detected. */
export function detectionEntries(options: BlameOptions): BlameOptionEntry[] {
	const detection = options.detection;
	const choosing = (changed: Partial<Detection>): BlameOptions => ({
		...options,
		detection: { ...detection, ...changed },
	});

	return [
		{
			text: "Ignore whitespace",
			checked: detection.ignoreWhitespace,
			enabled: true,
			chosen: choosing({ ignoreWhitespace: !detection.ignoreWhitespace }),
		},
		{
			text: "Detect lines moved within the file",
			checked: detection.moves || detection.copies,
			enabled: !detection.copies,
			chosen: choosing({ moves: !detection.moves }),
		},
		{
			text: "Detect lines moved or copied from other files",
			checked: detection.copies,
			enabled: true,
			chosen: choosing({ copies: !detection.copies }),
		},
	];
}

/** The ignore lists the options menu offers where the repository has the lists
 *  `offered` names and the reader has set `options`. */
export function ignoreListEntries(
	offered: IgnoreLists,
	options: BlameOptions,
): BlameOptionEntry[] {
	const lists = options.ignoreLists;
	const entries: BlameOptionEntry[] = [];
	if (offered.configured)
		entries.push({
			text: "Skip commits listed in blame.ignoreRevsFile",
			checked: lists.configured,
			enabled: true,
			chosen: {
				...options,
				ignoreLists: { ...lists, configured: !lists.configured },
			},
		});
	if (offered.root)
		entries.push({
			text: "Skip commits listed in .git-blame-ignore-revs",
			checked: lists.root,
			enabled: true,
			chosen: { ...options, ignoreLists: { ...lists, root: !lists.root } },
		});

	return entries;
}

/** Shows the blame options below `anchor` as checked entries, calling
 *  `onchange` with the options the reader's choice leaves. */
export async function showBlameOptionsMenu({
	anchor,
	offered,
	options,
	onchange,
}: {
	anchor: DOMRect;
	offered: IgnoreLists;
	options: BlameOptions;
	onchange: (chosen: BlameOptions) => void;
}): Promise<void> {
	const api = await nativeMenu();
	const items: (CheckMenuItem | MenuItem | PredefinedMenuItem)[] = [];
	const checkItems = async (entries: readonly BlameOptionEntry[]) => {
		for (const { chosen, ...entry } of entries)
			items.push(
				await api.CheckMenuItem.new({
					...entry,
					action: () => onchange(chosen),
				}),
			);
	};
	try {
		await checkItems(detectionEntries(options));
		items.push(await api.PredefinedMenuItem.new({ item: "Separator" }));
		const lists = ignoreListEntries(offered, options);
		await checkItems(lists);
		if (lists.length === 0)
			items.push(
				await api.MenuItem.new({
					text: "No ignore list in this repository",
					enabled: false,
				}),
			);

		const menu = await api.Menu.new({ items });
		try {
			await menu.popup(fileMenuPosition(anchor));
		} finally {
			await menu.close();
		}
	} finally {
		await Promise.all(items.map((item) => item.close()));
	}
}

/** What a failed blame offers the reader: to blame without the ignore lists
 *  where git refused one, and to read again otherwise. */
export interface RetryOffer {
	readonly action: string;
	readonly hint: string;
}

export function retryOffer(listRefused: boolean): RetryOffer {
	return listRefused
		? {
				action: "Blame without ignore lists",
				hint: "Click to blame without ignore lists.",
			}
		: { action: "Try again", hint: "Click to try again." };
}

function optionsFrom(held: Record<string, unknown>): BlameOptions {
	const lists = isRecord(held.ignoreLists) ? held.ignoreLists : {};
	const detection = isRecord(held.detection) ? held.detection : {};
	const defaults = GIT_BLAME_OPTIONS;

	return {
		ignoreLists: {
			configured: booleanOr(lists.configured, defaults.ignoreLists.configured),
			root: booleanOr(lists.root, defaults.ignoreLists.root),
		},
		detection: {
			ignoreWhitespace: booleanOr(
				detection.ignoreWhitespace,
				defaults.detection.ignoreWhitespace,
			),
			moves: booleanOr(detection.moves, defaults.detection.moves),
			copies: booleanOr(detection.copies, defaults.detection.copies),
		},
	};
}

function booleanOr(value: unknown, fallback: boolean): boolean {
	return typeof value === "boolean" ? value : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}
