import type { Detection } from "../../../lib/command-arguments.js";
import {
	showDiffViewMenu,
	type ViewToggle,
	viewToggles,
} from "../../../lib/diff/diff-view-menu.js";
import { PLAIN_DETECTION } from "../../../lib/history/blame-options.js";
import { preferencesWith } from "./diff-preferences.js";

export const EVERYTHING = { wraps: true, drawsInvisibles: true };

export function togglesShown(toggles: readonly ViewToggle[]) {
	return toggles.map(({ text, checked, enabled }) => ({
		text,
		checked,
		enabled,
	}));
}

export async function openBlameMenu(anchor: DOMRect) {
	const detections: Detection[] = [];
	await showDiffViewMenu({
		anchor,
		toggles: viewToggles(preferencesWith({}), EVERYTHING),
		blame: {
			detection: PLAIN_DETECTION,
			onchange: (detection) => detections.push(detection),
		},
	});

	return detections;
}
