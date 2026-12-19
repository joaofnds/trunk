import { fileMenuPosition } from "./file-menu.js";
import type { IgnoreLists } from "./line-author.js";
import {
	type CheckMenuItem,
	type MenuItem,
	nativeMenu,
} from "./native-menu.js";

/** How blame reads the lines of one repository, as the reader set it there. */
export interface BlameOptions {
	readonly ignoreLists: IgnoreLists;
}

/** The options of a repository the reader has set none in: the lists the
 *  user's git applies in their terminal. */
export const GIT_BLAME_OPTIONS: BlameOptions = {
	ignoreLists: { configured: true, root: false },
};

/** One choice the blame options menu offers, and the options it leaves. */
export interface BlameOptionEntry {
	readonly text: string;
	readonly checked: boolean;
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

/** The choices the options menu offers where the repository has the lists
 *  `offered` names and the reader has set `options`. */
export function blameOptionEntries(
	offered: IgnoreLists,
	options: BlameOptions,
): BlameOptionEntry[] {
	const lists = options.ignoreLists;
	const entries: BlameOptionEntry[] = [];
	if (offered.configured)
		entries.push({
			text: "Skip commits listed in blame.ignoreRevsFile",
			checked: lists.configured,
			chosen: {
				...options,
				ignoreLists: { ...lists, configured: !lists.configured },
			},
		});
	if (offered.root)
		entries.push({
			text: "Skip commits listed in .git-blame-ignore-revs",
			checked: lists.root,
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
	const items: (CheckMenuItem | MenuItem)[] = [];
	try {
		const entries = blameOptionEntries(offered, options);
		for (const { text, checked, chosen } of entries)
			items.push(
				await api.CheckMenuItem.new({
					text,
					checked,
					action: () => onchange(chosen),
				}),
			);
		if (entries.length === 0)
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
	const defaults = GIT_BLAME_OPTIONS.ignoreLists;

	return {
		ignoreLists: {
			configured: booleanOr(lists.configured, defaults.configured),
			root: booleanOr(lists.root, defaults.root),
		},
	};
}

function booleanOr(value: unknown, fallback: boolean): boolean {
	return typeof value === "boolean" ? value : fallback;
}

function isRecord(value: unknown): value is Record<string, unknown> {
	return typeof value === "object" && value !== null && !Array.isArray(value);
}
