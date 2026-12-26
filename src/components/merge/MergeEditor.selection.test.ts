import { beforeEach, describe, expect, it } from "vitest";
import {
	conflictRegion,
	mergedRegion,
} from "../../__tests__/helpers/factories.js";
import {
	lineText,
	selection,
} from "../../__tests__/helpers/merge/merge-editor.js";
import { MergeEditorHost } from "../../__tests__/helpers/merge/merge-editor-host.js";
import { sidesOf } from "../../__tests__/helpers/merge/merge-sides.js";
import { pressText } from "../../__tests__/helpers/press-text.js";
import { copiedCode } from "../../lib/diff/code-copy.js";
import MergeEditor from "./MergeEditor.svelte";

const LINES = Array.from({ length: 300 }, (_, i) => `line ${i + 1}`);

let host: MergeEditorHost;

beforeEach(async () => {
	host = MergeEditorHost.untilTestEnds();
	host.holds(
		sidesOf(conflictRegion(["ours"], ["theirs"]), mergedRegion(...LINES)),
	);
	await host.open();
	// The editor takes no scroll for the user's until its own has settled.
	host.scheduler.drawFrame();
});

describe(MergeEditor, () => {
	describe("a selection longer than the lines the page draws", () => {
		beforeEach(async () => {
			pressText(lineText("current", "line 2"));
			selection().setBaseAndExtent(
				lineText("current", "line 2"),
				5,
				lineText("current", "line 4"),
				6,
			);
			document.dispatchEvent(new Event("selectionchange"));
			await host.scrollTo("current", 200);
		});

		it("copies from where it started once its start has scrolled away", async () => {
			selection().extend(lineText("current", "line 200"), 4);

			expect(copiedCode(selection())).toBe(
				`2\n${LINES.slice(2, 199).join("\n")}\nline`,
			);
		});

		it("copies the same lines when it was not extended", () => {
			expect(copiedCode(selection())).toBe("2\nline 3\nline 4");
		});
	});
});
