import { Fzf, type FzfResultItem } from "fzf";
import type { EntryThere, FolderThere } from "../command-replies.js";
import { displayPositions } from "../files/path-filter.js";
import { shortcutLabel } from "../keyboard.js";
import { leftOut } from "../machines/mac-standing.js";
import { folderName } from "../path.js";
import { plural } from "../plural.js";
import type { PickerItem } from "./recent-picker-items.js";

type ListedFolder = Extract<FolderThere, { readonly kind: "listed" }>;

export interface FieldPath {
	readonly folder: string;
	readonly filter: string;
}

/** What the folder field's `value` names, `null` where it starts from neither
 *  home nor the root. */
export function fieldPath(value: string): FieldPath | null {
	if (value === "~") return { folder: "~", filter: "" };

	if (!value.startsWith("/") && !value.startsWith("~/")) return null;

	const cut = value.lastIndexOf("/");
	return { folder: value.slice(0, cut) || "/", filter: value.slice(cut + 1) };
}

export function fieldItems(
	field: FieldPath | null,
	folder: FolderThere | undefined,
	showHidden: boolean,
): PickerItem[] {
	if (field === null) {
		return [{ kind: "notice", text: "Type a path that starts with ~/ or /" }];
	}

	if (folder === undefined) {
		return [{ kind: "notice", text: "Listing folders…" }];
	}

	if (folder.kind !== "listed") return [];

	const shown = folder.entries.filter(
		(entry) => showHidden || field.filter.startsWith(".") || !entry.hidden,
	);

	return field.filter === ""
		? folderItems(folder, shown)
		: filteredItems(field, shown);
}

function folderItems(
	folder: ListedFolder,
	shown: readonly EntryThere[],
): PickerItem[] {
	const items: PickerItem[] = [];
	if (folder.repository) items.push({ kind: "here", name: folder.name });
	if (folder.path !== "/") {
		items.push({ kind: "up", path: parentOf(folder.path) });
	}
	for (const entry of shown) items.push({ kind: "entry", entry, marks: [] });
	items.push(...folderNotices(folder, shown.length));

	return items;
}

function filteredItems(
	{ folder, filter }: FieldPath,
	shown: readonly EntryThere[],
): PickerItem[] {
	const matched = matching(shown, filter);
	if (matched.length > 0) return matched;

	return [
		{ kind: "notice", text: `No folder matching "${filter}" in ${folder}` },
	];
}

function folderNotices(folder: ListedFolder, shown: number): PickerItem[] {
	const notices: string[] = [];
	if (shown === 0) notices.push(noneShown(folder.entries.length));
	if (folder.dropped > 0) notices.push(leftOut(folder.dropped));

	return notices.map((text) => ({ kind: "notice", text }));
}

function noneShown(hidden: number): string {
	if (hidden === 0) return "No folders here";

	return `${plural(hidden, "hidden folder")}. Type . or press ${shortcutLabel("⇧", ".")} to show ${hidden === 1 ? "it" : "them"}`;
}

function matching(
	entries: readonly EntryThere[],
	filter: string,
): PickerItem[] {
	const wanted = filter.toLowerCase();
	const nameOf = (result: FzfResultItem<EntryThere>) =>
		folderName(result.item.path).toLowerCase();
	const finder = new Fzf(entries, {
		selector: (entry) => folderName(entry.path),
		fuzzy: "v2",
		casing: "smart-case",
		normalize: true,
		tiebreakers: [
			(a, b) => Number(nameOf(b) === wanted) - Number(nameOf(a) === wanted),
			(a, b) => b.item.modified - a.item.modified,
		],
	});

	return finder.find(filter).map(({ item, positions }) => ({
		kind: "entry",
		entry: item,
		marks: displayPositions(folderName(item.path), positions),
	}));
}

function parentOf(path: string): string {
	const trimmed = path.replace(/\/+$/, "");
	return trimmed.slice(0, trimmed.lastIndexOf("/")) || "/";
}

export function fieldValueFor({
	path,
	home,
}: {
	readonly path: string;
	readonly home: string | undefined;
}): string {
	const shown = shownPath({ path, home });
	return shown.endsWith("/") ? shown : `${shown}/`;
}

export function completion(
	value: string,
	entry: EntryThere,
	{ home }: { readonly home: string | undefined },
): string {
	if (!entry.repository) return fieldValueFor({ path: entry.path, home });

	const folder =
		value === "~" ? "~/" : value.slice(0, value.lastIndexOf("/") + 1);
	return folder + folderName(entry.path);
}

export function shownPath({
	path,
	home,
}: {
	readonly path: string;
	readonly home: string | undefined;
}): string {
	if (home === undefined) return path;

	if (path === home) return "~";

	return path.startsWith(`${home}/`) ? `~${path.slice(home.length)}` : path;
}
