import { describe, expect, it } from "vitest";
import {
	greyedByWork,
	spinningKeyframes,
	underWayLabels,
} from "./work-under-way.js";

describe(spinningKeyframes, () => {
	it.each([
		[
			"<style>\n@keyframes turn {\n\tto {\n\t\ttransform: rotate(360deg);\n\t}\n}\n</style>",
			["turn"],
		],
		[
			"@keyframes whirl { from { rotate: 0deg; } to { rotate: 1turn; } }",
			["whirl"],
		],
	])("finds the spin a stylesheet keys in %s", (source, offences) => {
		expect(spinningKeyframes(source)).toEqual(offences);
	});

	it("leaves keyframes that fade rather than turn", () => {
		const flash =
			"@keyframes flash {\n\t0% {\n\t\tbackground-color: var(--color-hunk-flash);\n\t}\n}";

		expect(spinningKeyframes(flash)).toEqual([]);
	});
});

describe(underWayLabels, () => {
	it("finds a Button whose label says its work is under way", () => {
		expect(
			underWayLabels('<Button>\n{saving ? "Saving…" : "Save"}\n</Button>'),
		).toEqual(["Button at line 1"]);
	});

	it("leaves a Button whose label names a dialog it opens", () => {
		expect(
			underWayLabels('<Button>{review ? "Review and Save…" : "Save"}</Button>'),
		).toEqual([]);
	});
});

describe(greyedByWork, () => {
	it.each([
		["<Button disabled={file.saving}>Reset</Button>", ["Button at line 1"]],
		["<Button disabled={busy}>Restart</Button>", ["Button at line 1"]],
		[
			"<Button>Close</Button>\n<RowAction disabled={saving} />",
			["RowAction at line 2"],
		],
		[
			'<Button disabled={!resolved || stopped.isHeld("abort")}>Abort</Button>',
			["Button at line 1"],
		],
		[
			"<CancelConfirm cancel={{ disabled: running, onclick }} {confirm} />",
			["CancelConfirm at line 1"],
		],
	])(
		"finds the control that other work greys at once in %s",
		(source, found) => {
			expect(greyedByWork(source)).toEqual(found);
		},
	);

	it.each([
		"<Button held={file.saving}>Reset</Button>",
		"<Button busy={saving} disabled={!savable}>Save</Button>",
		"<Button {disabled}>Save</Button>",
		"<CancelConfirm {cancel} confirm={{ busy: running, disabled: !ready }} />",
		"<Tab disabled={session.committing}>Amend</Tab>",
	])("leaves %s", (source) => {
		expect(greyedByWork(source)).toEqual([]);
	});
});
