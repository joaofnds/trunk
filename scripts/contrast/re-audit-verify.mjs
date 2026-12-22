// The contrast gate: every audited text/background pair in src/tokens.css against
// its WCAG target. Started as the post-fix verification of the 2026-06-22
// app-wide AAA re-audit; runs as `just contrast` inside `just check`.
// Parses tokens LIVE from src/tokens.css via contrast.mjs, so it tracks the theme.
// Run: bun scripts/contrast/re-audit-verify.mjs   (exit 1 if any target missed)

import { readFileSync } from "node:fs";
import { compose, contrast, ratio, resolve, TOKENS, verdict } from "./contrast.mjs";

let fails = 0;
const rows = [];
function record(label, r, target, grade) {
	const ok = r >= target;
	if (!ok) fails++;
	rows.push(`  ${ok ? "OK " : "!! "} ${r.toFixed(2)} ${grade} (>=${target}) ${label}`);
}
// A text target carries a WCAG grade. Below AA there is no letter to print: the
// target is a non-text floor the design chose.
function check(label, fg, base, { layers = [], opacity = null, target = 7 } = {}) {
	const r = contrast(fg, base, { layers, opacity: opacity ?? undefined });
	record(label, r, target, target >= 4.5 ? verdict(r).padEnd(4) : "non-text");
}
// Two opaque surfaces against each other (a patch against the line it sits on).
function checkSurfaces(label, base, layersA, layersB, target) {
	record(label, ratio(compose(base, layersA), compose(base, layersB)), target, "non-text");
}
const section = (t) => rows.push(`\n== ${t} ==`);

function paintOf(source, selector, property) {
	const rule = new RegExp(`^\\s*${RegExp.escape(selector)}\\s*\\{([^}]+)\\}`, "gmu");
	const declaration = new RegExp(`^\\s*${property}:\\s*([^;]+);`, "gmu");
	const paint = [...source.matchAll(rule)]
		.flatMap(([, body]) => [...body.matchAll(declaration)])
		.at(-1)?.[1];
	if (!paint) throw new Error(`Missing ${property} in ${selector}.`);
	return paint.replace(/\s+/gu, " ").trim();
}

// The source diff views sit in DiffPanel's --bg-1 pane; a rendered markdown
// block paints --bg-0 itself (.rendered-block.md-*.no-wash).
const PANEL = "var(--bg-1)";
const PAGE = "var(--bg-0)";
const t = (c, p) => `color-mix(in oklch, ${c} ${p}%, transparent)`;
const appCss = readFileSync(new URL("../../src/app.css", import.meta.url), "utf8");
const repoRow = ".keyed-list.repo-rows";
const REPO_SELECTION = paintOf(appCss, repoRow, "--color-selected-row");
const REPO_SELECTION_KEY = paintOf(appCss, repoRow, "--color-selected-row-key");

section('CommitRow ": " separator (--fg-4 -> --fg-2): default AAA, transient AA');
check("resting", "var(--fg-2)", PANEL);
check("hover", "var(--fg-2)", "var(--bg-hover)");
check("selected", "var(--fg-2)", PANEL, { layers: [REPO_SELECTION] });
check("current-search-match (transient)", "var(--fg-2)", PANEL, { layers: ["var(--color-search-current)"], target: 4.5 });

const SYN = ["keyword", "string", "comment", "number", "type", "function", "variable", "punctuation", "attribute", "property"];
const SELECTION_BAND = { active: 1.4, inactive: 1.25 };
const wordSelector = ":is(.word-add, .word-delete, .merge-word)";
const wordInks = SYN.map((hue) => [hue, paintOf(appCss, wordSelector, `--color-syn-${hue}`)]);
wordInks.push(
	["plain text", "var(--color-diff-text)"],
	["whitespace", paintOf(appCss, wordSelector, "--color-invisible")],
	["trailing whitespace", paintOf(appCss, wordSelector, "--color-trailing-ws-fg")],
);

function checkWord(name, base, layers, word) {
	const patch = [...layers, word];
	checkSurfaces(`${name} word stands apart from its line`, base, layers, patch, 2);
	for (const [role, ink] of wordInks) {
		check(`${name} ${role} on word`, ink, base, { layers: patch });
	}

	for (const [state, fill] of [
		["active", paintOf(appCss, wordSelector, "--color-selection")],
		["inactive", "var(--color-selection-inactive)"],
	]) {
		const selected = [...patch, fill];
		checkSurfaces(`${state} selection against ${name} word`, base, patch, selected, SELECTION_BAND[state]);
		for (const [role, ink] of wordInks) {
			check(`${name} ${role} on word in ${state} selection`, ink, base, { layers: selected, target: 4.5 });
		}
	}
}

section("Changed words in source diffs");
for (const origin of ["add", "delete"]) {
	const line = `var(--color-diff-${origin}-bg)`;
	const word = `var(--color-diff-word-${origin}-bg)`;
	checkWord(origin, PANEL, [line], word);
	checkWord(`selected ${origin}`, PANEL, [line, "var(--color-selected-lines)"], word);
}

section("Syntax hues on context, add, delete and selected lines");
const LINE_TINTS = { context: [], add: ["var(--diff-add-bg)"], del: ["var(--diff-del-bg)"], "selected add": ["var(--diff-add-bg)", "var(--color-selected-lines)"], "selected del": ["var(--diff-del-bg)", "var(--color-selected-lines)"] };
let worstSyn = { r: Infinity, label: "" };
for (const hue of SYN) {
	for (const [tint, layers] of Object.entries(LINE_TINTS)) {
		const r = contrast(`var(--color-syn-${hue})`, PANEL, { layers });
		if (r < worstSyn.r) worstSyn = { r, label: `syn-${hue} on ${tint}` };
		if (r < 7) record(`syn-${hue} on ${tint}`, r, 7, verdict(r).padEnd(4));
	}
}
record(`worst of ${SYN.length} hues x ${Object.keys(LINE_TINTS).length} tints: ${worstSyn.label}`, worstSyn.r, 7, verdict(worstSyn.r).padEnd(4));

section("Text selection keeps each token's own ink over a translucent band");
// Every ink stays AA over the band, and the band takes what is left: no
// translucent fill reaches WCAG 1.4.11's 3:1 against these lines while the
// syntax hues it keeps stay AA. docs/decisions/2026-12-10-text-selection-paint.md
const markdownLinkInk = appCss.match(
	/^(?:\.markdown-body a,\s*a\.review-commit-link|a\.review-commit-link,\s*\.markdown-body a)\s*\{[^}]*?\bcolor:\s*([^;]+);/m,
)?.[1];
if (!markdownLinkInk) {
	throw new Error("Missing the shared Markdown link ink.");
}
for (const [state, fill] of [
	["active", "var(--color-selection)"],
	["inactive", "var(--color-selection-inactive)"],
]) {
	if (resolve(fill).a === 1) {
		throw new Error("WebKit darkens an opaque selection fill; keep its alpha explicit.");
	}
	for (const [line, base, tints] of [
		...Object.entries(LINE_TINTS).map(([line, tints]) => [line, PANEL, tints]),
		["gutter-selected add", PANEL, ["var(--color-diff-add-bg)", "var(--color-selected-lines)"]],
		["gutter-selected del", PANEL, ["var(--color-diff-delete-bg)", "var(--color-selected-lines)"]],
		["merge current", PAGE, ["var(--color-merge-current-line)"]],
		["merge incoming", PAGE, ["var(--color-merge-incoming-line)"]],
		["code fence", PAGE, ["var(--color-muted-bg)"]],
	]) {
		const layers = [...tints, fill];
		for (const hue of SYN) {
			check(`${state} ${line} selection on ${hue}`, `var(--color-syn-${hue})`, base, { layers, target: 4.5 });
		}
		check(`${state} ${line} selection on plain text`, "var(--color-diff-text)", base, { layers, target: 4.5 });
		checkSurfaces(`${state} selection against ${line}`, base, tints, layers, SELECTION_BAND[state]);
	}
	for (const base of [PAGE, PANEL, "var(--color-surface-raised)"]) {
		for (const ink of ["var(--color-text-strong)", "var(--color-text)", "var(--color-text-muted)"]) {
			check(`${state} prose selection on ${ink} in ${base}`, ink, base, { layers: [fill], target: 4.5 });
		}
		checkSurfaces(`${state} selection against ${base}`, base, [], [fill], SELECTION_BAND[state]);
	}
	const card = "var(--color-comment-card-bg)";
	const agentReply = t("var(--color-accent-alt)", 6);
	check(`${state} selection on commit reference in prose`, markdownLinkInk, card, { layers: [agentReply, fill], target: 4.5 });
	check(`${state} selection on commit reference in inline code`, markdownLinkInk, card, { layers: [agentReply, "var(--color-surface-chip)", fill], target: 4.5 });
	check(`${state} selection on commit reference in fenced code`, markdownLinkInk, card, { layers: [agentReply, "var(--color-muted-bg)", fill], target: 4.5 });
	for (const origin of ["add", "del"]) {
		check(`${state} selection on stale ${origin} excerpt`, "var(--color-text-subtle)", PAGE, { layers: [...LINE_TINTS[origin], fill], target: 4.5 });
	}
	for (const [mark, base, layers, ink] of [
		["rendered addition", PAGE, ["var(--color-md-word-add-bg)", fill], "var(--color-text)"],
		["rendered deletion", PAGE, ["var(--color-md-word-delete-bg)", fill], "var(--color-text)"],
		["Find match", PANEL, ["var(--color-accent)", fill], "var(--color-on-accent)"],
		["inline code", "var(--color-comment-card-bg)", ["var(--color-muted-bg)", fill], "var(--color-text)"],
		["trailing whitespace", PANEL, [...LINE_TINTS["selected del"], "var(--color-trailing-ws-bg)", fill], "var(--color-trailing-ws-fg)"],
	]) {
		check(`${state} selection on ${mark}`, ink, base, { layers, target: 4.5 });
	}
}

section("Merge comparison and editable Output");
for (const hue of SYN) check(`context and Output syntax ${hue}`, `var(--color-syn-${hue})`, PAGE);
check("plain context text", "var(--color-diff-text)", PAGE);
check("context line number", "var(--color-text-muted)", PAGE);
check("whitespace in context and Output", "var(--color-invisible)", PAGE);
check("trailing whitespace in context and Output", "var(--color-trailing-ws-fg)", PAGE, { layers: ["var(--color-trailing-ws-bg)"] });
check("plain Output text", "var(--color-text)", PAGE);
check("Output caret against the page", "var(--color-text)", PAGE, { target: 3 });
for (const [side, accent] of [["current", "var(--color-merge-current)"], ["incoming", "var(--color-merge-incoming)"]]) {
	const line = `var(--color-merge-${side}-line)`;
	const word = `var(--color-merge-${side}-word)`;
	for (const hue of SYN) check(`${side} syntax ${hue}`, `var(--color-syn-${hue})`, PAGE, { layers: [line] });
	check(`${side} plain conflict text`, "var(--color-diff-text)", PAGE, { layers: [line] });
	for (const [action, color] of [["take", "--color-text-muted"], ["taken", "--color-success"], ["remove", "--color-danger"]]) {
		check(`${side} ${action} icon`, `var(${color})`, PAGE, { layers: [line], target: 3 });
	}
	check(`${side} line number`, "var(--color-text-muted)", PAGE, { layers: [line] });
	check(`${side} line rail`, accent, PAGE, { layers: [line], target: 3 });
	check(`${side} whitespace on line`, "var(--color-invisible)", PAGE, { layers: [line] });
	check(`${side} trailing whitespace on line`, "var(--color-trailing-ws-fg)", PAGE, { layers: [line, "var(--color-trailing-ws-bg)"] });
	const faint = `var(--color-merge-${side}-line-faint)`;
	checkWord(side, PAGE, [line], word);
	checkWord(`untaken ${side}`, PAGE, [faint], word);
	for (const hue of SYN) check(`${side} untaken syntax ${hue}`, `var(--color-syn-${hue})`, PAGE, { layers: [faint] });
	check(`${side} untaken plain conflict text`, "var(--color-diff-text)", PAGE, { layers: [faint] });
	check(`${side} untaken line number`, "var(--color-text-muted)", PAGE, { layers: [faint] });
	check(`${side} take icon on an untaken line`, "var(--color-text-muted)", PAGE, { layers: [faint], target: 3 });
}

section("Merge sides: the side's soft Take buttons and its chips on the bars");
for (const [side, ink, fill] of [
	["current", "var(--color-merge-current)", "var(--color-accent-bg)"],
	["incoming", "var(--color-merge-incoming)", "var(--color-merge-incoming-bg)"],
]) {
	check(`${side} Take button label`, ink, "var(--color-surface)", { layers: [fill] });
	check(`${side} chip label`, ink, "var(--color-surface)", { layers: [t(ink, 14)] });
	check(`${side} partly taken status`, ink, "var(--color-surface)", { layers: [t(ink, 9)] });
}
check("taken status", "var(--color-success)", "var(--color-surface)", { layers: ["var(--color-success-bg)"] });
check("unresolved status", "var(--color-text-muted)", "var(--color-surface)");

section("Merge Output: where each line came from, the conflicts left, and the choices on a seam");
for (const [side, ink] of [["current", "var(--color-merge-current)"], ["incoming", "var(--color-merge-incoming)"]]) {
	check(`${side} provenance chevron in the Output gutter`, ink, PAGE, { layers: [`var(--color-merge-${side}-line)`], target: 3 });
}
check("seam where a conflict has nothing taken", "var(--color-warning)", PAGE, { target: 3 });
check("conflicts left on the Output bar", "var(--color-warning)", "var(--color-surface)");
check("all resolved on the Output bar", "var(--color-success)", "var(--color-surface)");
check("key legend on its bar", "var(--color-text-muted)", "var(--color-surface)");
check("chooser conflict status", "var(--color-text-muted)", "var(--color-surface-raised)");
check("chooser Take Current", "var(--color-merge-current)", "var(--color-surface-raised)", { layers: ["var(--color-accent-bg)"] });
check("chooser Take Both", "var(--color-text)", "var(--color-surface-raised)");
check("chooser Take Incoming", "var(--color-merge-incoming)", "var(--color-surface-raised)", { layers: ["var(--color-merge-incoming-bg)"] });

section("Rendered markdown marks (TRUNK-166): primary text on a mark sitting alone on the page");
for (const [origin, word, rule] of [
	["add", "var(--color-md-word-add-bg)", "var(--ok)"],
	["del", "var(--color-md-word-delete-bg)", "var(--err)"],
]) {
	check(`${origin} text on mark`, "var(--color-diff-text)", PAGE, { layers: [word] });
	check(`${origin} text on mark inside a code span`, "var(--color-diff-text)", PAGE, { layers: [word, "var(--color-muted-bg)"] });
	check(`${origin} strike/underline rule on mark (non-text, 3:1)`, rule, PAGE, { layers: [word], target: 3 });
	checkSurfaces(`${origin} mark stands apart from the page`, PAGE, [], [word], 2);
}

section("invisible-char marker (translucent fg-3 -> opaque L0.78): single diff tints AAA");
check("context", "var(--color-invisible)", PANEL);
check("resting add", "var(--color-invisible)", PANEL, { layers: ["var(--diff-add-bg)"] });
check("selected add", "var(--color-invisible)", PANEL, { layers: ["var(--diff-add-bg)", "var(--color-selected-lines)"] });
check("selected del", "var(--color-invisible)", PANEL, { layers: ["var(--diff-del-bg)", "var(--color-selected-lines)"] });

section("trailing-ws glyph (new --color-trailing-ws-fg L0.90): stacks AAA");
check("context + tws", "var(--color-trailing-ws-fg)", PANEL, { layers: ["var(--color-trailing-ws-bg)"] });
check("selected del + tws", "var(--color-trailing-ws-fg)", PANEL, { layers: ["var(--diff-del-bg)", "var(--color-selected-lines)", "var(--color-trailing-ws-bg)"] });

section("Danger buttons (--err 0.72 -> 0.76 lifts --color-danger): AAA on tinted chrome");
check("Abort (banner info tint + danger-bg)", "var(--color-danger)", PANEL, { layers: ["var(--color-banner-info-bg)", "var(--color-danger-bg)"] });
check("plain danger label on bg-1", "var(--color-danger)", PANEL, { layers: ["var(--color-danger-bg)"] });

section("Diff action glyphs at rest and under the pointer");
const inlineDiff = readFileSync(new URL("../../src/components/diff/HunkView.svelte", import.meta.url), "utf8");
const splitDiff = readFileSync(new URL("../../src/components/diff/SplitView.svelte", import.meta.url), "utf8");
const diffActionGroup = readFileSync(new URL("../../src/components/diff/DiffActionGroup.svelte", import.meta.url), "utf8");
const button = readFileSync(new URL("../../src/lib/ui/Button.svelte", import.meta.url), "utf8");
const hunkRows = [
	["inline Hunk", paintOf(inlineDiff, ".hunk-toolbar", "background")],
	["split Hunk", paintOf(splitDiff, ".split-hunk-header", "background")],
];
for (const [name, surface] of hunkRows) {
	check(`${name} location`, "var(--color-text)", surface);
	check(`${name} scope`, "var(--color-text-muted)", surface, { target: 4.5 });
}
check("File location", "var(--color-text-muted)", PANEL, { target: 4.5 });
check("File name", "var(--color-text)", PANEL);
for (const side of ["add", "delete"]) {
	const layers = [`var(--color-diff-${side}-bg)`, "var(--color-selected-lines)", t("var(--color-hover)", 60)];
	check(`${side} gutter sign`, `var(--color-diff-${side})`, PAGE, { layers, target: 3 });
	check(`${side} active gutter number`, "var(--color-text-strong)", PAGE, { layers });
}
const actionGroup = paintOf(diffActionGroup, ".header::before", "background");
const actionHover = paintOf(button, ".compact-header", "--color-hover");
check("header scope label", "var(--color-text)", actionGroup);
check("selected lines scope label", "var(--color-text-muted)", "var(--color-surface-raised)");
for (const [action, tone] of [["Comment", "accent"], ["Discard", "danger"], ["Stage", "success"], ["Unstage", "warning"]]) {
	const glyph = `var(--color-${tone})`;
	check(`${action} on its group`, glyph, actionGroup, { target: 3 });
	for (const [scope, surface] of [["group", actionGroup], ["File", PANEL], ...hunkRows]) {
		check(`${action} ${scope} hover`, glyph, surface, { layers: [actionHover], target: 3 });
		check(`${action} ${scope} pressed`, glyph, surface, { layers: ["var(--color-selected-segment)"], target: 3 });
	}
}
check("selected lines Comment", "var(--color-accent)", "var(--color-surface-raised)", { target: 3 });
check("selected lines Comment hover", "var(--color-accent)", "var(--color-hover)", { target: 3 });

section("FileRow status badges on resting rows");
check("D resting (AAA)", "var(--color-status-deleted)", PANEL, { layers: [t("var(--color-status-deleted)", 6)] });
check("R resting (AAA)", "var(--color-status-renamed)", PANEL, { layers: [t("var(--color-status-renamed)", 6)] });

section("ReviewPanel orphan comment (opacity-on-text removed)");
check("fileref dim -> solid --fg-3", "var(--fg-3)", "var(--color-surface)");
check("diff gutter now full --fg-2 (add line)", "var(--color-text-muted)", "var(--color-bg)", { layers: ["var(--color-diff-add-bg)"] });

const THREAD_TONES = [
	["open", "var(--color-thread-open)"],
	["addressed", "var(--color-thread-addressed)"],
	["done", "var(--color-thread-done)"],
	["dismissed", "var(--color-thread-dismissed)"],
	["stale", "var(--color-thread-stale)"],
];

section("State-aware review count pills and filter control (TRUNK-155)");
for (const [state, color] of THREAD_TONES) {
	check(`${state} pill`, "var(--accent-fg)", color);
}
check("review filter selector", "var(--color-text)", "var(--color-surface)");

section("Review state pills and thread attribution (TRUNK-334)");
for (const [state, color] of THREAD_TONES.filter(([state]) => state !== "dismissed")) {
	check(`${state} pill label on a card`, color, "var(--color-comment-card-bg)", { layers: [t(color, 12)] });
	check(`${state} pill label on the panel`, color, "var(--color-surface)", { layers: [t(color, 12)] });
}
const rangeListSource = readFileSync(new URL("../../src/components/diff/ExactVirtualList.svelte", import.meta.url), "utf8");
const rangeEdge = paintOf(
	rangeListSource,
	".exact-virtual-viewport",
	"--comment-range-edge",
);
const activeRangeEdge = paintOf(rangeListSource, ".exact-virtual-viewport", "--comment-range-active");
const activeRangeNumber = paintOf(rangeListSource, ".exact-virtual-viewport", "--range-number-color")
	.replace("var(--comment-range-active)", activeRangeEdge);
const flashRangeNumber = paintOf(
	rangeListSource,
	".range-edge-row:has(:global(.run-flash))",
	"--range-number-color",
);
for (const [line, layers] of Object.entries(LINE_TINTS)) {
	check(`comment range edge on ${line}`, rangeEdge, PANEL, { layers, target: 3 });
	check(`comment range edge on flashing ${line}`, activeRangeEdge, PANEL, {
		layers: [...layers, "var(--color-hunk-flash)"],
		target: 3,
	});
	check(`active comment range line number on ${line}`, activeRangeNumber, PANEL, { layers, target: 4.5 });
	check(`active comment range line number on flashing ${line}`, flashRangeNumber, PANEL, {
		layers: [...layers, "var(--color-hunk-flash)"],
		target: 4.5,
	});
}
check("comment range edge beside its card", rangeEdge, PANEL, { target: 3 });
check("active comment range edge beside its card", activeRangeEdge, PANEL, { target: 3 });
check("active comment scope on a card header", activeRangeEdge, "var(--color-comment-card-header-bg)", { target: 4.5 });
check("excerpt line number on an added line", "var(--color-text-muted)", "var(--color-comment-card-bg)", { layers: ["var(--color-diff-add-bg)"] });
check("excerpt line number on a removed line", "var(--color-text-muted)", "var(--color-comment-card-bg)", { layers: ["var(--color-diff-delete-bg)"] });
check("excerpt line number on a context line", "var(--color-text-muted)", "var(--color-comment-card-bg)");
check("dismissed pill label on a card", "var(--color-thread-dismissed)", "var(--color-comment-card-bg)", { layers: ["var(--color-hover)"] });
check("agent name on a card", "var(--color-accent-alt)", "var(--color-comment-card-bg)");
for (const [state, color] of THREAD_TONES.filter(([state]) => state !== "stale")) {
	check(`${state} thread count in the diff gutter`, "var(--color-on-accent)", color);
}
for (const [state, color] of THREAD_TONES) {
	check(`${state} comment count on a resting row`, color, "var(--color-surface)");
	check(`${state} comment count on a hovered row`, color, "var(--color-hover)");
	check(`${state} comment count on a selected row`, color, "var(--color-selected-row)");
}

section("Review commit references");
const commitReferenceFocus = appCss.match(
	/^a\.review-commit-link:focus-visible\s*\{[^}]*?\boutline:\s*[1-9]\d*px\s+solid\s+([^;]+);/m,
)?.[1];
if (!commitReferenceFocus) {
	throw new Error("Missing the review commit reference focus outline.");
}
for (const [label, base, layers] of [
	["hash chip", "var(--color-surface-chip)", []],
	["comment card", "var(--color-comment-card-bg)", []],
	["agent reply", "var(--color-comment-card-bg)", [t("var(--color-accent-alt)", 6)]],
	["fenced code in an agent reply", "var(--color-comment-card-bg)", [t("var(--color-accent-alt)", 6), "var(--color-muted-bg)"]],
]) {
	check(`commit reference on ${label}`, markdownLinkInk, base, { layers });
	check(`commit reference focus ring on ${label}`, commitReferenceFocus, base, { layers, target: 3 });
}

section("Unread marker and count (TRUNK-156)");
check("unread label on a card header", "var(--color-accent-strong)", "var(--color-comment-card-header-bg)");
check("unread label on a settled card header", "var(--color-accent-strong)", "var(--color-comment-card-bg)");
check("unread count in the panel header", "var(--color-accent-strong)", "var(--color-surface)");
check("unread dot on a card header", "var(--color-accent)", "var(--color-comment-card-header-bg)", { target: 3 });
check("unread dot on a settled card header", "var(--color-accent)", "var(--color-comment-card-bg)", { target: 3 });
check("unread dot in the panel header", "var(--color-accent)", "var(--color-surface)", { target: 3 });

section("File filter matches");
check("file filter match on a selected row", "var(--color-accent-strong)", "var(--color-selected-row)");
check("file filter match under the pointer", "var(--color-accent-strong)", "var(--color-hover)");
for (const surface of ["bg", "surface", "surface-raised", "hover", "selected-row"]) {
	checkSurfaces(`matched space on ${surface}`, `var(--color-${surface})`, [], [t("var(--color-accent-strong)", 45)], 3);
}

section("MachineBand (a machine that is not connected, a StatusLine over the repository pane's --color-bg)");
check("the sentence", "var(--color-text)", "var(--color-bg)");
check("why it is not connected, and what Trunk does next", "var(--color-text-muted)", "var(--color-bg)");
check("attention dot, retrying by itself", "var(--color-warning)", "var(--color-bg)", { target: 3 });
check("fault dot, needs a change", "var(--color-danger)", "var(--color-bg)", { target: 3 });
check("spinner, a try asked for", "var(--color-accent)", "var(--color-bg)", { target: 3 });
check("attention dot before a commit that waits on the machine, on the detail pane", "var(--color-warning)", "var(--color-surface)", { target: 3 });
check("fault dot before a commit that waits on the machine, on the detail pane", "var(--color-danger)", "var(--color-surface)", { target: 3 });

section("Chip (lineage pills and branch chips, on --color-surface, the merge banner and the staging header)");
check("accent chip label", "var(--color-accent-strong)", "var(--color-surface)", { layers: ["var(--color-chip-accent-bg)"] });
check("accent chip label under the pointer", "var(--color-accent-strong)", "var(--color-surface)", { layers: ["var(--color-chip-accent-bg-hover)"] });
check("neutral chip label", "var(--color-text)", "var(--color-surface)", { layers: ["var(--color-muted-bg)"] });
check("neutral chip label under the pointer", "var(--color-text)", "var(--color-surface)", { layers: ["var(--color-muted-bg-hover)"] });
check("accent chip label on the merge banner", "var(--color-accent-strong)", "var(--color-surface)", { layers: ["var(--color-banner-warning-bg)", "var(--color-chip-accent-bg)"] });
check("accent chip label on the merge banner under the pointer", "var(--color-accent-strong)", "var(--color-surface)", { layers: ["var(--color-banner-warning-bg)", "var(--color-chip-accent-bg-hover)"] });
check("accent chip label on the staging header", "var(--color-accent-strong)", "var(--color-surface-raised)", { layers: ["var(--color-chip-accent-bg)"] });
check("accent chip label on the staging header under the pointer", "var(--color-accent-strong)", "var(--color-surface-raised)", { layers: ["var(--color-chip-accent-bg-hover)"] });

// The open tab's fill stands 1.06:1 off the bar and its edge 1.5:1, short of the
// 3:1 a state mark needs, so its label's medium weight is what tells it apart.
section("Repository tab (on the top bar's --color-surface)");
check("resting tab label", "var(--color-text-muted)", "var(--color-surface)");
check("tab label under the pointer", "var(--color-text)", "var(--color-surface)", { layers: [t("var(--color-hover)", 35)] });
check("open tab label", "var(--color-text-strong)", "var(--color-surface-chip)");
check("dirty dot on a resting tab", "var(--color-accent)", "var(--color-surface)", { target: 3 });
check("dirty dot on the open tab", "var(--color-accent)", "var(--color-surface-chip)", { target: 3 });
check("yellow machine glyph, retrying by itself on a resting tab", "var(--color-warning)", "var(--color-surface)", { target: 3 });
check("yellow machine glyph, retrying by itself on the open tab", "var(--color-warning)", "var(--color-surface-chip)", { target: 3 });
check("red machine glyph, needs a change on a resting tab", "var(--color-danger)", "var(--color-surface)", { target: 3 });
check("red machine glyph, needs a change on the open tab", "var(--color-danger)", "var(--color-surface-chip)", { target: 3 });
check("machine glyph's spinner, a try asked for on a resting tab", "var(--color-accent)", "var(--color-surface)", { target: 3 });
check("machine glyph's spinner, a try asked for on the open tab", "var(--color-accent)", "var(--color-surface-chip)", { target: 3 });

section("Repository tab groups (on the top bar's --color-surface)");
const tabBar = readFileSync(new URL("../../src/components/TabBar.svelte", import.meta.url), "utf8");
const repositoryTab = readFileSync(new URL("../../src/components/tabs/RepositoryTab.svelte", import.meta.url), "utf8");
const chip = readFileSync(new URL("../../src/lib/ui/Chip.svelte", import.meta.url), "utf8");
const railPaint = paintOf(tabBar, ".group-rail", "--color-group-rail");
const groupDrag = paintOf(tabBar, ".strip-slot.drag-source.grouped", "background-color");
const tabHover = paintOf(repositoryTab, ".tab-item:hover", "background");
const openChipHover = paintOf(chip, ".chip-lane-hover:hover", "background");
const foldedChipHover = paintOf(chip, '.chip-lane-hover[aria-expanded="false"]:hover', "background");
const closedChipHover = paintOf(chip, ".chip-hollow-hover:hover", "background");
for (let index = 0; index < 8; index++) {
	const lane = `var(--lane-${index})`;
	const inLane = (paint) => paint.replaceAll("var(--lane)", lane);
	const surface = "var(--color-surface)";
	const rail = inLane(railPaint);
	const dragged = inLane(groupDrag);
	checkSurfaces(`lane ${index} group rail`, surface, [rail], [], 3);
	checkSurfaces(`lane ${index} group rail while dragged`, surface, [dragged, rail], [dragged], 3);
	check(`lane ${index} grouped tab label while dragged`, "var(--color-text-muted)", surface, { layers: [dragged] });
	check(`lane ${index} grouped tab label under the pointer while dragged`, "var(--color-text)", surface, { layers: [dragged, tabHover] });
	for (const tone of ["accent", "warning", "danger"]) {
		check(`lane ${index} grouped tab ${tone} marker while dragged`, `var(--color-${tone})`, surface, { layers: [dragged, tabHover], target: 3 });
	}
	for (const [mode, layers] of [
		["open", [dragged, inLane(openChipHover)]],
		["folded", [dragged, inLane(foldedChipHover)]],
		["closed", [inLane(closedChipHover)]],
	]) {
		check(`lane ${index} ${mode} group label, count and icon`, lane, surface, { layers, target: 4.5 });
	}
}

section("Blame column: an author's disc, and their runs under the pointer (on the diff's --color-surface)");
const blameCell = readFileSync(new URL("../../src/components/diff/BlameCell.svelte", import.meta.url), "utf8");
const avatar = readFileSync(new URL("../../src/components/Avatar.svelte", import.meta.url), "utf8");
const pointedRun = paintOf(blameCell, ".pointed", "background");
const discInk = paintOf(avatar, ".colored", "color");
for (let index = 0; index < 8; index++) {
	const author = `var(--author-${index})`;
	const layers = [pointedRun.replaceAll("var(--author)", author)];
	check(`author ${index} initials on their disc`, discInk, author);
	checkSurfaces(`author ${index} disc against the column`, PANEL, [author], [], 3);
	check(`author ${index} name and age under the pointer`, "var(--color-text)", PANEL, { layers });
}

// WCAG 1.4.11: a mark that identifies a control or its state stands 3:1 off what
// touches it. The off track stands 1.4:1 off the group, so the thumb is what
// marks a switch and where it rests its state. A disabled switch is exempt.
const GROUP = "var(--color-surface-group)";
section("Switch (in a SettingsGroup, on --color-surface-group)");
check("thumb on the group", "var(--color-text-strong)", GROUP, { target: 3 });
check("thumb on the off track", "var(--color-text-strong)", "var(--color-border-strong)", { target: 3 });
check("thumb on the on track", "var(--color-text-strong)", "var(--color-accent-deep)", { target: 3 });
check("on track on the group", "var(--color-accent-deep)", GROUP, { target: 3 });
check("focus ring on the group", "var(--color-accent)", GROUP, { target: 3 });

section("SettingsGroup (its title on the window's --color-surface-raised, its rows on --color-surface-group)");
check("the group's title", "var(--color-text-strong)", "var(--color-surface-raised)");
check("a row's label", "var(--color-text-strong)", GROUP);
check("a row's detail", "var(--color-text-muted)", GROUP);

// The dot carries the state beside the sentence, which says it in words, so the
// dot is held to the 3:1 a graphic needs and the words to text contrast.
section("StatusLine (in a SettingsGroup, on --color-surface-group)");
check("the sentence", "var(--color-text)", GROUP);
check("the reasons and the raw cause", "var(--color-text-muted)", GROUP);
check("on dot", "var(--color-success)", GROUP, { target: 3 });
check("off dot", "var(--color-text-subtle)", GROUP, { target: 3 });
check("attention dot", "var(--color-warning)", GROUP, { target: 3 });
check("fault dot", "var(--color-danger)", GROUP, { target: 3 });
check("busy spinner", "var(--color-accent)", GROUP, { target: 3 });

// The chevron is the mark that says whether the fold is open, so it is held to
// the 3:1 a graphic needs wherever a Disclosure sits.
section("Disclosure (the chevron in the muted label's color)");
check("chevron on the window's raised surface", "var(--color-text-muted)", "var(--color-surface-raised)", { target: 3 });
check("chevron in a SettingsGroup", "var(--color-text-muted)", GROUP, { target: 3 });

section("A keyed list's selected entry while it holds the focus (src/app.css lifts it one neutral step and draws its text strong)");
const KEY = ["var(--color-selected-row-key)"];
for (const [list, base] of [["a list on the surface", PANEL], ["the palette on the raised surface", "var(--color-surface-raised)"]]) {
	check(`label on ${list}`, "var(--color-text-strong)", base, { layers: KEY });
	check(`secondary text on ${list}`, "var(--color-text-muted)", base, { layers: KEY, target: 4.5 });
	check(`subtle text on ${list}`, "var(--color-text-subtle)", base, { layers: KEY, target: 4.5 });
	check(`focus ring on ${list}`, "var(--color-accent)", base, { layers: KEY, target: 3 });
}
for (const role of ["new", "modified", "deleted", "renamed", "typechange", "conflicted"]) {
	check(`${role} file status on the lifted row`, `var(--color-status-${role})`, PANEL, { layers: KEY, target: 4.5 });
}
check("file filter match on the lifted row", "var(--color-accent-strong)", PANEL, { layers: KEY, target: 4.5 });
checkSurfaces("the lifted row against the grey a list without the keys keeps (measured, not gated)", PANEL, KEY, ["var(--color-selected-row)"], 1);

section("Selected commits and files (on the graph and detail pane's --color-surface)");
for (const [state, fill, text] of [
	["resting", REPO_SELECTION, "var(--color-text)"],
	["with focus", REPO_SELECTION_KEY, "var(--color-text-strong)"],
]) {
	check(`label on selection ${state}`, text, PANEL, { layers: [fill] });
	check(`secondary text on selection ${state}`, "var(--color-text-muted)", PANEL, { layers: [fill], target: 4.5 });
	check(`file filter match on selection ${state}`, "var(--color-accent-strong)", PANEL, { layers: [fill] });
	checkSurfaces(`matched space on selection ${state}`, PANEL, [fill], [fill, t("var(--color-accent-strong)", 45)], 3);
	for (const role of ["new", "modified", "deleted", "renamed", "typechange", "conflicted"]) {
		const ink = `var(--color-status-${role})`;
		check(`${role} file status on selection ${state}`, ink, PANEL, { layers: [fill, t(ink, 6)], target: 4.5 });
	}
	check(`unknown file status on selection ${state}`, "var(--color-text)", PANEL, { layers: [fill, t("var(--color-text)", 6)], target: 4.5 });
	for (const [tone, ink] of THREAD_TONES) {
		check(`${tone} comment count on selection ${state}`, ink, PANEL, { layers: [fill], target: 4.5 });
	}
	check(`pending base ring on selection ${state}`, "var(--color-warning)", PANEL, { layers: [fill], target: 3 });
}

section("Hover and pressed states, drawn in neutral steps");
check("a menu item's label under the pointer", "var(--color-text-strong)", "var(--color-hover)");
check("a pressed toggle's label on the selected segment's fill", "var(--color-text-strong)", PANEL, { layers: ["var(--color-selected-segment)"] });
checkSurfaces("a pressed toggle's fill against the toolbar (measured, not gated)", PANEL, ["var(--color-selected-segment)"], [], 1);
check("a pressed toggle's frame against the toolbar (measured, not gated)", "var(--color-border-strong)", PANEL, { target: 1 });
checkSurfaces("selected diff lines against an unselected context line (measured, not gated)", PANEL, ["var(--color-selected-lines)"], [], 1);
check("selected diff lines' frame against a context line (measured, not gated)", "var(--color-border-strong)", PANEL, { target: 1 });

section("Segmented TabStrip (the commit form's mode, on --color-surface)");
const tabStrip = readFileSync(new URL("../../src/lib/ui/TabStrip.svelte", import.meta.url), "utf8");
const modeFill = paintOf(tabStrip, '[role="tablist"]', "--color-selected-segment");
const modeTrack = "var(--color-bg)";
check("resting label", "var(--color-text-subtle)", modeTrack, { target: 4.5 });
check("resting label under the pointer", "var(--color-text)", modeTrack);
check("selected label", "var(--color-text-strong)", modeTrack, { layers: [modeFill] });

section("Review marks on a commit row (on the graph's --color-surface)");
check("message in the review session", "var(--color-text)", PANEL, { layers: ["var(--color-review-session)"] });
check("author and date in the review session", "var(--color-text-muted)", PANEL, { layers: ["var(--color-review-session)"] });
check("message on the pending base", "var(--color-text)", PANEL, { layers: ["var(--color-warning-bg)"] });
check("author and date on the pending base (transient, while a range is picked)", "var(--color-text-muted)", PANEL, { layers: ["var(--color-warning-bg)"], target: 4.5 });
check("the pending base's ring against its tint", "var(--color-warning)", PANEL, { layers: ["var(--color-warning-bg)"], target: 3 });

section("TextField and TextArea (a field on --color-bg, a palette's on --color-surface-raised)");
check("text in a field", "var(--color-text)", "var(--color-bg)");
check("a title's text in its field", "var(--color-text-strong)", "var(--color-bg)");
check("placeholder in a field", "var(--color-text-muted)", "var(--color-bg)");
check("text in a palette's field", "var(--color-text)", "var(--color-surface-raised)");
check("placeholder in a palette's field", "var(--color-text-muted)", "var(--color-surface-raised)");
// A field nobody can type in fills with --color-muted-bg, which lets the surface
// under it through, so its text is checked on each surface a field sits on.
for (const surface of ["bg", "surface", "surface-raised"]) {
	check(`text in a read-only field on ${surface}`, "var(--color-text)", `var(--color-${surface})`, { layers: ["var(--color-muted-bg)"] });
	check(`focus ring over a read-only field on ${surface}`, "var(--color-accent)", `var(--color-${surface})`, { layers: ["var(--color-muted-bg)"], target: 3 });
}

section("Rebase DROP row (--opacity-dimmed 0.6 -> 0.8): message AAA, date AA (transient)");
check("message --fg-1", "var(--fg-1)", "var(--color-selected-row)", { opacity: 0.8 });
check("author --fg-1", "var(--fg-1)", "var(--color-selected-row)", { opacity: 0.8 });
check("date --fg-2 (transient)", "var(--fg-2)", "var(--color-selected-row)", { opacity: 0.8, target: 4.5 });

section("Toast, on the raised surface everything floating sits on");
check("a notice's message", "var(--color-text)", "var(--color-surface-raised)");
check("a failure's message on its tint", "var(--color-danger)", "var(--color-toast-error-bg)", { target: 4.5 });

section("Floating finder");
check("placeholder and match count", "var(--color-text-muted)", "var(--color-surface-chip)");

section("Search-dim (new --opacity-search-dim 0.75): non-match content AA (transient)");
check("row sub-text --fg-2 / bg-1", "var(--fg-2)", PANEL, { opacity: 0.75, target: 4.5 });
check("graph ref pill (worst lane-2) non-match", "var(--lane-2)", PANEL, { layers: [t("var(--lane-2)", 14)], opacity: 0.75, target: 4.5 });

section("Popover, the raised surface a menu or panel opens on");
check("a panel's text", "var(--color-text)", "var(--color-surface-raised)");
check("a panel's muted text", "var(--color-text-muted)", "var(--color-surface-raised)", { target: 4.5 });
check("a panel's error", "var(--color-danger)", "var(--color-surface-raised)", { target: 4.5 });

section("Progress: the accent fill is the mark, its track is decoration");
check("a bar's fill on its track in the updates panel", "var(--color-accent)", "var(--color-surface-raised)", { layers: ["var(--color-muted-bg)"], target: 3 });
for (const surface of ["bg", "surface", "surface-raised"]) {
	check(`a ring's arc on --color-${surface}`, "var(--color-accent)", `var(--color-${surface})`, { target: 3 });
}

console.log(rows.join("\n"));
console.log(`\n${fails === 0 ? "ALL TARGETS MET" : `${fails} TARGET(S) MISSED`}`);
process.exit(fails === 0 ? 0 : 1);
