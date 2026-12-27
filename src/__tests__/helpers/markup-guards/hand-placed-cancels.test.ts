import { describe, expect, it } from "vitest";
import { handPlacedCancels } from "./hand-placed-cancels.js";

describe(handPlacedCancels, () => {
	it.each([
		[
			'<Button variant="primary" onclick={save}>Save</Button>\n<Button onclick={close}>Cancel</Button>',
			["Cancel at line 2"],
		],
		[
			"<div>\n\t<Button onclick={close}>\n\t\tCancel\n\t</Button>\n\t<Button onclick={save}>{label}</Button>\n</div>",
			["Cancel at line 2"],
		],
		[
			"<Button>Retry</Button>\n{#if oncancel}\n\t<Button onclick={oncancel}>Cancel</Button>\n{/if}",
			["Cancel at line 3"],
		],
	])("finds the Cancel beside another button in %s", (source, offences) => {
		expect(handPlacedCancels(source)).toEqual(offences);
	});

	it.each([
		"<Button onclick={close}>Cancel</Button>",
		"<Button>Cancel download</Button><Button>Close</Button>",
		"<p>Opening…</p>\n<Button onclick={close}>Cancel</Button>",
		'<CancelConfirm cancel={{ onclick }} confirm={{ label: "Save", onclick }} />',
		"{#snippet a()}<Button>Cancel</Button>{/snippet}{#snippet b()}<Button>Save</Button>{/snippet}",
	])("leaves %s", (source) => {
		expect(handPlacedCancels(source)).toEqual([]);
	});
});
