import { render } from "@testing-library/svelte";
import type { DiffPreferences } from "../../../lib/diff/diff-preferences.svelte.js";
import { clockContext } from "../clock-context.js";
import DiffPanel from "./controlled-diff-panel.svelte";
import { testDiff } from "./diff-panel-files.js";
import { diffProps } from "./shown-diff.js";

export function showSharingPreferences(
	diffPreferences: DiffPreferences,
	path = testDiff.path,
) {
	return render(DiffPanel, {
		props: diffProps({
			file: { ...testDiff, path },
			diffPreferences,
		}),
		context: clockContext(),
	});
}
