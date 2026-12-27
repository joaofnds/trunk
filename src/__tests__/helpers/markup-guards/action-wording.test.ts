import { describe, expect, it } from "vitest";
import { sentenceCasedLabels, titleCasedTooltips } from "./action-wording.js";

describe(sentenceCasedLabels, () => {
	it.each([
		["<Button>Add note</Button>", ['"Add note" at line 1']],
		[
			"<Button>\n\t<Plus />\n\t<span>Comment on a file…</span>\n</Button>",
			['"Comment on a file…" at line 3'],
		],
		["<Button>Set As Base</Button>", ['"Set As Base" at line 1']],
		["<Button>Download update</Button>", ['"Download update" at line 1']],
		[
			'<Button>{previewing ? "Write it" : "Preview"}</Button>',
			['"Write it" at line 1'],
		],
		[
			'<Button>Comment on {plural(count, "line")}</Button>',
			['"line" at line 1'],
		],
		[
			"{#snippet words()}Line history{/snippet}\n<Button>{@render words()}</Button>",
			['"Line history" at line 1'],
		],
		["<Button>{#if open}Show less{/if}</Button>", ['"Show less" at line 1']],
	])("finds the button in %s", (source, offences) => {
		expect(sentenceCasedLabels("A.svelte", { source })).toEqual(offences);
	});

	it.each([
		[
			'<CancelConfirm confirm={{ label: "Delete review", onclick }} />',
			['"Delete review" at line 1'],
		],
		[
			'<InputDialog confirmLabel="Create branch" />',
			['"Create branch" at line 1'],
		],
		['<ComposerFrame submitLabel="Add note" />', ['"Add note" at line 1']],
	])("finds the words %s hands to a button", (source, offences) => {
		expect(sentenceCasedLabels("A.svelte", { source })).toEqual(offences);
	});

	it.each([
		[
			'const e = { text: "Copy path", action: copy };',
			['"Copy path" at line 1'],
		],
		[
			`const e = { text: \`Move \${head} to here\`, action: move };`,
			['"Move {…} to here" at line 1'],
		],
		[
			'const e = { text: "Blame options", groups };',
			['"Blame options" at line 1'],
		],
		[
			'const e = { text: all ? "Close all" : "Close", action: close };',
			['"Close all" at line 1'],
		],
		['const e = { text: "Wrap lines", checked };', ['"Wrap lines" at line 1']],
		[
			'ask("Sure?", { title: "Drop", okLabel: "Drop it" });',
			['"Drop it" at line 1'],
		],
		[
			'const fix = { label: "Try again", runs: step };',
			['"Try again" at line 1'],
		],
	])(
		"finds the menu entry or button a script makes in %s",
		(source, offences) => {
			expect(sentenceCasedLabels("a.ts", { source })).toEqual(offences);
		},
	);

	it.each([
		['<Dialog title="Merge base" />', ['"Merge base" at line 1']],
		['<FindPalette title="{name} font" />', ['"font" at line 1']],
		[
			'<RebaseMessageDialog title={squash ? "Edit it all" : "Reword"} />',
			['"Edit it all" at line 1'],
		],
		[
			'<Popover role="dialog" aria-label="Edit group" />',
			['"Edit group" at line 1'],
		],
	])("finds the title of the dialog in %s", (source, offences) => {
		expect(sentenceCasedLabels("A.svelte", { source })).toEqual(offences);
	});

	it.each([
		[
			'ask("Sure?", { title: "Delete reply", okLabel: "Delete" });',
			['"Delete reply" at line 1'],
		],
		[
			'open({ title: "Merge message", message });',
			['"Merge message" at line 1'],
		],
		[
			'const words = { title: "File history", placeholder: "Find a file" };',
			['"File history" at line 1'],
		],
		[
			'const end = { title: "Merge message", done: "Merge completed" };',
			['"Merge message" at line 1'],
		],
	])("finds the title of a dialog a script opens in %s", (source, offences) => {
		expect(sentenceCasedLabels("a.ts", { source })).toEqual(offences);
	});

	it.each([
		"<Button>Add Note</Button>",
		"<Button>Compare with <span>{oid}</span></Button>",
		"<Button>Move Up</Button>",
		"<Button>{label}</Button>",
		'<Button aria-label="Close diff" tooltip="Close diff"><X /></Button>',
		'<Button>{mode === "lower" ? "Raise" : "Lower"}</Button>',
		"<LinkButton>Show more</LinkButton>",
		'<TextField label="Branch name" />',
		'<Dialog title="Send {review.id}?" />',
		'<EmptyState title="No changes to show" />',
		'<script>const words = { title: "File History", label: "Find a file", placeholder: "Find…" };</script>\n<FindPalette title={words.title} label={words.label} />',
	])("leaves %s", (source) => {
		expect(sentenceCasedLabels("A.svelte", { source })).toEqual([]);
	});

	it.each([
		`const e = { text: \`Merge \${shown} into \${head}\`, action: merge };`,
		'const e = { text: "Set as Review Base", action: set };',
		'const e = { text: "Pull (Rebase)", action: pull };',
		'const note = { text: "This folder is empty", kind: "notice" };',
		'const field = { key: "name", label: "Branch name" };',
		'const pane = { title: "File history", nothing: "No commit." };',
	])("leaves %s", (source) => {
		expect(sentenceCasedLabels("a.ts", { source })).toEqual([]);
	});
});

describe(titleCasedTooltips, () => {
	it.each([
		['<Button icon tooltip="Close Diff" />', ['"Close Diff" at line 1']],
		[
			'<p data-tooltip="Archived: Bring It Back" />',
			['"Archived: Bring It Back" at line 1'],
		],
		[
			'<Badge\n\ttooltip={on ? "Hide Threads" : "Show threads"} />',
			['"Hide Threads" at line 2'],
		],
	])("finds the tooltip in %s", (source, offences) => {
		expect(titleCasedTooltips(source)).toEqual(offences);
	});

	it.each([
		'<Button tooltip="Copy SHA" />',
		'<Button tooltip="Next match (Shift+Enter)" />',
		'<Button tooltip="Close {name}" />',
		'<p data-tooltip="The code is gone. Jump to code is unavailable." />',
		'<Button tooltip="Take all Current" />',
		"<Button>Close Diff</Button>",
	])("leaves %s", (source) => {
		expect(titleCasedTooltips(source)).toEqual([]);
	});
});
