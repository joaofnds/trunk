import { describe, expect, it } from "vitest";
import { textareasOnLabelLeading } from "./textarea-leading.js";

describe(textareasOnLabelLeading, () => {
	it("finds a textarea on a text step with no leading", () => {
		expect(
			textareasOnLabelLeading(
				'<textarea class="text-callout"></textarea>\n<textarea class="text-callout leading-normal"></textarea>\n<textarea class="field"></textarea>',
			),
		).toEqual(["<textarea> at line 1"]);
	});
});
