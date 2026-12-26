import type { EntryThere } from "../../../lib/command-replies.js";
import type { FieldPath } from "../../../lib/picker/recent-picker-folder.js";

export function entryAt(
	path: string,
	is: Partial<EntryThere> = {},
): EntryThere {
	return {
		name: `tailnet://m5p${path}`,
		path,
		repository: false,
		hidden: false,
		modified: 0,
		...is,
	};
}

export function filteredField(filter: string): FieldPath {
	return { folder: "~/code", filter };
}
