import { describe, expect, it } from "vitest";
import { lateStatusRegions } from "./late-status-regions.js";

describe(lateStatusRegions, () => {
	it.each([
		['{#if busy}<p role="status">Saving…</p>{/if}', "<p> at line 1"],
		['{#if found}\n<b aria-live="polite">{found}</b>{/if}', "<b> at line 2"],
		[
			'{#if busy}<StatusLine tone="busy">Saving…</StatusLine>{/if}',
			"<StatusLine> at line 1",
		],
		['{#each jobs as job}<p role="status">{job}</p>{/each}', "<p> at line 1"],
	])(
		"finds %s, a status region that arrives with its words",
		(markup, offence) => {
			expect(lateStatusRegions(markup)).toEqual([offence]);
		},
	);

	it.each([
		'<p role="status">{#if busy}Saving…{/if}</p>',
		'<StatusLine tone="on">Shared</StatusLine>',
		"{#if machine}<StatusLine {tone} children={said ? sentence : undefined} />{/if}",
		'{#if error}<p role="alert">{error}</p>{/if}',
	])(
		"leaves %s, which has its region before its words or is an alert",
		(markup) => {
			expect(lateStatusRegions(markup)).toEqual([]);
		},
	);
});
