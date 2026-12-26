import type { RecordedItem } from "../../../drive-menu.js";

export function recordedItem(
	label: string,
	props: Partial<RecordedItem> = {},
): RecordedItem {
	return { label, enabled: true, submenu: null, action: null, ...props };
}
