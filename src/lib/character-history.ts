import { codeLine } from "./diff-utils.js";
import type {
	Change,
	FileAtCommit,
	FileChange,
	FileHistories,
	FollowedLine,
	Trail,
	TrailLine,
} from "./file-history.js";
import {
	type LastChange,
	type LineAuthor,
	type LineAuthors,
	refusalDetail,
	type UncommittedChange,
	uncommittedLabel,
} from "./line-author.js";
import type { DiffHunk } from "./types.js";

/** The most cells the comparison of one change may fill, one for each pair of
 *  an older and a newer character, past which the trace stops there. */
export const ALIGNMENT_LIMIT = 1_000_000;

/** Text selected on one line: the line's number and text, and where the
 *  selection starts and ends in it, in UTF-16 code units. */
export interface SelectedCharacters {
	readonly line: number;
	/** The whole line. */
	readonly text: string;
	readonly from: number;
	readonly to: number;
}

/** Text selected on a line a view drew, with the trail the press of that line
 *  took to the commits. */
export interface PressedText extends SelectedCharacters {
	readonly trail: Trail;
}

/** Git's checkout, which wrote a line on disk in another form than the one Git
 *  stores, as where it expands an `$Id$`. */
export interface Checkout {
	readonly commit: null;
	readonly change: "checkout";
}

export const CHECKOUT: Checkout = { commit: null, change: "checkout" };

const CHECKOUT_NAME = "Git's checkout";

/** What wrote characters the trace met: a commit, a change not committed yet,
 *  or Git's checkout. */
export type Credit = LastChange | Checkout;

/** Who or what a credit names, in words. */
export function creditName(by: Credit): string {
	if (by.commit !== null) return by.name;
	if (by.change === "checkout") return CHECKOUT_NAME;
	return uncommittedLabel(by);
}

/** A credit in a few characters: a commit's short SHA, or what wrote the
 *  characters where no commit holds them. */
export function creditShort(by: Credit): string {
	if (by.commit !== null) return by.commit.slice(0, 7);
	return creditName(by);
}

/** Where the trace compared a line with the text before it, which names the
 *  possible matches it met there: a commit's change to a line of the file, an
 *  uncommitted change to a line of the trail against one version below it, by
 *  their places in the trail, or Git's checkout. */
export type TraceStep =
	| { readonly kind: "commit"; readonly commit: string; readonly line: number }
	| {
			readonly kind: "uncommitted";
			readonly trailLine: number;
			readonly below: number;
	  }
	| { readonly kind: "checkout" };

const CHECKOUT_STEP: TraceStep = { kind: "checkout" };

/** Where a piece of a line starts and ends, in UTF-16 code units. */
export interface TextRange {
	readonly from: number;
	readonly to: number;
}

/** The text that stood where an edit wrote, or that it removed, in the file
 *  before the edit. */
export interface EarlierText {
	/** What stood there, with any line breaks it ran across. */
	readonly text: string;
	/** The line it started on, and where in that line. */
	readonly line: number;
	readonly lineText: string;
	readonly from: number;
}

/** One place an edit changed the traced text: what it wrote there, which is
 *  empty where it only removed text, and what stood there before it, if
 *  anything did. */
export interface TextChange {
	readonly wrote: TextRange;
	readonly earlier: EarlierText | null;
}

/** A change that wrote some of the traced characters, or removed text from
 *  between two of them, on the line as it left it. */
export interface TextEdit {
	readonly kind: "edit";
	readonly by: Credit;
	readonly line: string;
	readonly changes: readonly TextChange[];
}

/** One way the characters of a possible match could have come about: from text
 *  that stood on a line before the change, or written by the change. */
export type Reading =
	| {
			readonly kind: "earlier";
			readonly line: number;
			readonly lineText: string;
			readonly from: number;
			readonly to: number;
	  }
	| { readonly kind: "written" };

/** Characters a change could have left in more than one way, so the trace
 *  stops there rather than choose one. */
export interface PossibleMatch {
	readonly kind: "possible_match";
	readonly by: Credit;
	readonly step: TraceStep;
	readonly line: string;
	readonly characters: TextRange;
	readonly readings: readonly Reading[];
}

/** Why the trace of some characters stopped short of the change that wrote
 *  them: the history ends at a shallow clone's edge, the change is too large to
 *  compare, or git's diff of the commit does not hold the line blame named. */
export type StopReason = "history_ends" | "too_large" | "unmatched";

export interface TraceStop {
	readonly kind: "stopped";
	readonly by: Credit;
	/** The line the trace stopped on, as the change left it. */
	readonly line: string;
	readonly reason: StopReason;
}

/** A possible match the reader chose a reading of, which the trace followed. */
export interface FollowedMatch {
	readonly kind: "followed_match";
	readonly by: Credit;
	readonly line: string;
	readonly characters: TextRange;
	/** The choice followed, the very one the trace was given. */
	readonly choice: ChosenReading;
}

/** A reading the reader chose for a possible match, for the trace to follow. */
export interface ChosenReading {
	readonly match: PossibleMatch;
	readonly reading: Reading;
}

/** Where the trace of a character ended: the edit that wrote it, a possible
 *  match, or a stop. */
export type TraceEnd = TextEdit | PossibleMatch | TraceStop;

/** What the trace met at one change. */
export type TraceEvent = TraceEnd | FollowedMatch;

/** Adjacent selected characters whose trace ended on the same event. */
export interface CharacterRun {
	readonly text: string;
	readonly origin: TraceEnd;
}

export interface CharacterHistory {
	/** The selected text, in order, in runs of characters with one origin. */
	readonly runs: readonly CharacterRun[];
	/** What the trace met: at Git's checkout first, then at the changes not
	 *  committed yet in the order the press passed them, then at the commits,
	 *  the newest first. */
	readonly events: readonly TraceEvent[];
}

/** The commits the trace met, newest first and each once, as a file's history
 *  lists them, with the lines the trace followed through each. */
export function changesOf(history: CharacterHistory): readonly FileChange[] {
	return [...metByCommit(history).values()].map(changeMet);
}

/** What the trace met at each commit, keyed by the commit's SHA, the newest
 *  commit first. */
export function eventsByCommit(
	history: CharacterHistory,
): ReadonlyMap<string, readonly TraceEvent[]> {
	return new Map(
		[...metByCommit(history)].map(([commit, met]) => [
			commit,
			met.map(({ event }) => event),
		]),
	);
}

/** What wrote characters where no commit holds them, and what the trace met
 *  there. */
export interface NotCommitted {
	readonly by: UncommittedChange | Checkout;
	readonly events: readonly TraceEvent[];
}

/** What the trace met at each change no commit holds, in the order it met
 *  them: Git's checkout, then the uncommitted changes from the newest. */
export function notCommitted(
	history: CharacterHistory,
): readonly NotCommitted[] {
	const met: { by: UncommittedChange | Checkout; events: TraceEvent[] }[] = [];
	for (const event of history.events) {
		const { by } = event;
		if (by.commit !== null) continue;

		const same = met.find((credit) => credit.by.change === by.change);
		if (same === undefined) met.push({ by, events: [event] });
		else same.events.push(event);
	}

	return met;
}

/** An event the trace met at a commit, with the commit's author. */
interface MetAtCommit {
	readonly event: TraceEvent;
	readonly author: LineAuthor;
}

function metByCommit(
	history: CharacterHistory,
): ReadonlyMap<string, readonly MetAtCommit[]> {
	const byCommit = new Map<string, MetAtCommit[]>();
	for (const event of history.events) {
		const author = event.by;
		if (author.commit === null) continue;

		const met = byCommit.get(author.commit);
		if (met === undefined) byCommit.set(author.commit, [{ event, author }]);
		else met.push({ event, author });
	}

	return byCommit;
}

function changeMet(met: readonly MetAtCommit[]): FileChange {
	const { author } = met[0];
	return {
		commit: author.commit,
		summary: author.summary,
		authorName: author.name,
		authorTime: author.time,
		path: author.sourcePath,
		change: changeMadeBy(author),
		lines: linesMet(met),
	};
}

function changeMadeBy(author: LineAuthor): Change {
	if (author.before === null)
		return author.boundary ? { kind: "edited" } : { kind: "added" };
	if (author.before.path !== author.sourcePath)
		return { kind: "renamed", oldPath: author.before.path, edited: true };
	return { kind: "edited" };
}

function linesMet(met: readonly MetAtCommit[]): readonly FollowedLine[] {
	const lines = new Map<number, FollowedLine>();
	for (const { event, author } of met)
		lines.set(author.sourceLine, {
			number: author.sourceLine,
			text: event.line,
			written: true,
		});

	return [...lines.values()].sort((a, b) => a.number - b.number);
}

/** Blame named no commit for a line of a version a commit holds, so the trace
 *  has no change to follow it back through. */
export class NoCommitBlamed extends Error {
	constructor(readonly line: number) {
		super(`git blamed no commit for line ${line}`);
	}
}

/** Where a trace reads a line's last change and the change a commit made. */
export interface TraceSources {
	/** Blames as a plain `git blame` does, with no ignore list and no moves or
	 *  copies looked past, so each line it names holds the text it was asked about. */
	readonly authors: LineAuthors;
	readonly histories: FileHistories;
}

/** The history of each character of `pressed`, from the line as the view drew
 *  it, through Git's checkout where it wrote that line and the changes not
 *  committed yet along the press's trail, back through the changes to its line
 *  to the commit that wrote it, following each reading in `chosen` where the
 *  trace meets its possible match, in the order they were chosen. */
export function tracePressed(
	pressed: PressedText,
	sources: TraceSources,
	chosen: readonly ChosenReading[] = [],
): Promise<CharacterHistory> {
	const { trail } = pressed;
	const place: Place =
		trail.checkout === null
			? { kind: "trail", trail, at: 0 }
			: { kind: "checkout", trail };

	return trace(pressed, place, sources, chosen);
}

async function trace(
	selected: SelectedCharacters,
	place: Place,
	sources: TraceSources,
	chosen: readonly ChosenReading[],
): Promise<CharacterHistory> {
	const characters = spotsOf([
		{ number: selected.line, text: selected.text },
	]).filter((spot) => spot.from < selected.to && spot.to > selected.from);
	if (characters.length === 0) return { runs: [], events: [] };

	const origins: TraceEnd[] = [];
	const events: Ranked[] = [];

	let strands: readonly Strand[] = [
		{
			place,
			text: selected.text,
			traced: characters.map((spot, character) => ({
				character,
				at: spot.at,
			})),
		},
	];
	while (strands.length > 0) {
		const steps = await Promise.all(
			strands.map((strand) => stepBack(strand, sources, chosen)),
		);
		steps.forEach((step, at) => {
			for (const event of step.events)
				events.push({ event, rank: rankOf(strands[at].place, event.by) });
			for (const [character, origin] of step.ended) origins[character] = origin;
		});
		strands = steps.flatMap((step) => step.earlier);
	}

	return {
		runs: runsOf(characters, origins),
		events: events.toSorted(byRank).map(({ event }) => event),
	};
}

/** Where a version of the file stands that the trace follows characters on:
 *  a commit's file, a line of a press's trail, or the line a view drew as Git's
 *  checkout wrote it, which the trail's first line holds as Git stores it. */
type Place = CommitPlace | TrailPlace | CheckoutPlace;

interface CommitPlace {
	readonly kind: "commit";
	readonly file: FileAtCommit;
	readonly line: number;
}

interface TrailPlace {
	readonly kind: "trail";
	readonly trail: Trail;
	/** The line's place in the trail. */
	readonly at: number;
}

interface CheckoutPlace {
	readonly kind: "checkout";
	readonly trail: Trail;
}

/** Selected characters the trace follows on one line of one version of the
 *  file, each by its place in the selection and its place in the line. */
interface Strand {
	readonly place: Place;
	readonly text: string;
	readonly traced: readonly Traced[];
}

interface Traced {
	/** Its place among the selected characters. */
	readonly character: number;
	/** Its place among the characters of the strand's line. */
	readonly at: number;
}

/** An event and where it goes among the others: by what met it, and then by the
 *  version the trail passed or the commit's time. */
interface Ranked {
	readonly event: TraceEvent;
	readonly rank: readonly [number, number];
}

const AT_CHECKOUT = 0;
const UNCOMMITTED = 1;
const COMMITTED = 2;

function rankOf(place: Place, by: Credit): readonly [number, number] {
	if (by.commit !== null) return [COMMITTED, -by.time];
	if (place.kind === "trail")
		return [UNCOMMITTED, place.trail.lines[place.at].version];
	return [AT_CHECKOUT, 0];
}

function byRank(a: Ranked, b: Ranked): number {
	return a.rank[0] - b.rank[0] || a.rank[1] - b.rank[1];
}

/** What the trace met at the change that last changed a strand's line: the
 *  events, the one each character's trace ended on there, and the strands to
 *  follow into the version before the change. */
interface Step {
	readonly events: readonly TraceEvent[];
	readonly ended: readonly (readonly [number, TraceEnd])[];
	readonly earlier: readonly Strand[];
}

function stepBack(
	strand: Strand,
	sources: TraceSources,
	chosen: readonly ChosenReading[],
): Promise<Step> {
	const { place } = strand;
	switch (place.kind) {
		case "commit":
			return stepAtCommit(strand, place, sources, chosen);
		case "trail":
			return Promise.resolve(stepOnTrail(strand, place, chosen));
		case "checkout":
			return Promise.resolve(stepAtCheckout(strand, place, chosen));
	}
}

async function stepAtCommit(
	strand: Strand,
	place: CommitPlace,
	sources: TraceSources,
	chosen: readonly ChosenReading[],
): Promise<Step> {
	const author = await lastChangeOf(place, sources.authors);
	if (author.boundary) return stopped(strand, author, "history_ends");

	const before = author.before;
	if (before === null) return compared(strand, author, [], chosen);

	const hunks = await sources.histories.hunksBetween(before.commit, {
		commit: author.commit,
		path: author.sourcePath,
	});
	const hunk = hunks.find((hunk) =>
		hunk.lines.some(
			(line) =>
				line.origin === "Add" &&
				line.new_lineno === author.sourceLine &&
				codeLine(line) === strand.text,
		),
	);
	if (hunk === undefined) return stopped(strand, author, "unmatched");

	const comparison: Comparison = {
		step: { kind: "commit", commit: author.commit, line: author.sourceLine },
		sides: sidesOf(
			sideOf(hunk, "Delete"),
			sideOf(hunk, "Add"),
			author.sourceLine,
		),
		placeOf: (line) => ({ kind: "commit", file: before, line }),
	};

	return compared(strand, author, [comparison], chosen);
}

async function lastChangeOf(
	place: CommitPlace,
	authors: LineAuthors,
): Promise<LineAuthor> {
	const credits = await authors.creditsOf({
		side: { type: "commit", oid: place.file.commit },
		path: place.file.path,
		lines: { first: place.line, last: place.line },
		shownId: null,
		ignoreWhitespace: false,
	});
	if (credits.status === "refused")
		throw new Error(refusalDetail(credits.reason));

	const [change] = credits.changes;
	if (change === undefined || change.commit === null)
		throw new NoCommitBlamed(place.line);

	return change;
}

/** The step at a line of the trail, by what the change that made its version
 *  did to it. */
function stepOnTrail(
	strand: Strand,
	place: TrailPlace,
	chosen: readonly ChosenReading[],
): Step {
	const { trail, at } = place;
	const line = trail.lines[at];
	const fate = line.fate;
	if (fate === null)
		throw new Error(`The trail does not follow line ${line.line}`);

	switch (fate.kind) {
		case "at_start":
			return moved(strand, startOf(trail, line));
		case "too_large":
			return stopped(strand, changeOf(trail, line), "too_large");
		case "kept":
			return kept(strand, place, fate.below, chosen);
		case "replaced": {
			const comparisons = fate.by.map(({ hunk }) =>
				replacedIn(trail, at, line, hunk),
			);
			return compared(strand, changeOf(trail, line), comparisons, chosen);
		}
	}
}

/** The step at a line a change kept as the line at `below`, which takes the
 *  characters on as they are where its text reads the same, and compares the
 *  two where the diffs ignored whitespace that differs. */
function kept(
	strand: Strand,
	place: TrailPlace,
	below: number,
	chosen: readonly ChosenReading[],
): Step {
	const { trail, at } = place;
	const line = trail.lines[at];
	const by = changeOf(trail, line);
	const keptAs = trail.lines[below];
	const belowPlace: Place = { kind: "trail", trail, at: below };
	// The trail omits the kept line's text only where it reads as this one does.
	if (keptAs.text === null || keptAs.text === strand.text)
		return moved(strand, belowPlace);

	const comparison: Comparison = {
		step: { kind: "uncommitted", trailLine: at, below: keptAs.version },
		sides: sidesOf(
			[{ number: keptAs.line, text: keptAs.text }],
			[{ number: line.line, text: strand.text }],
			line.line,
		),
		placeOf: () => belowPlace,
	};

	return compared(strand, by, [comparison], chosen);
}

/** The comparison of the line at `at` through the hunk at `hunk`, which wrote
 *  it in place of the hunk's removed lines. */
function replacedIn(
	trail: Trail,
	at: number,
	line: TrailLine,
	hunk: number,
): Comparison {
	const { below, removed, added } = trail.hunks[hunk];
	const places = new Map(
		removed.map((place) => [trail.lines[place].line, place]),
	);

	return {
		step: { kind: "uncommitted", trailLine: at, below },
		sides: sidesOf(
			removed.map((place) => numbered(trail.lines[place])),
			added.map((place) => numbered(trail.lines[place])),
			line.line,
		),
		placeOf: (number) => {
			const place = places.get(number);
			if (place === undefined)
				throw new Error(`The hunk removed no line ${number}`);
			return { kind: "trail", trail, at: place };
		},
	};
}

function numbered(line: TrailLine): NumberedLine {
	if (line.text === null)
		throw new Error(`The trail sent no text for line ${line.line}`);

	return { number: line.line, text: line.text };
}

/** The step at the line a view drew as Git's checkout wrote it, against the
 *  line as Git stores it. */
function stepAtCheckout(
	strand: Strand,
	place: CheckoutPlace,
	chosen: readonly ChosenReading[],
): Step {
	const { trail } = place;
	const stored = trail.lines[0];
	if (stored.text === null) return stopped(strand, CHECKOUT, "too_large");

	const comparison: Comparison = {
		step: CHECKOUT_STEP,
		sides: sidesOf(
			[{ number: stored.line, text: stored.text }],
			[{ number: stored.line, text: strand.text }],
			stored.line,
		),
		placeOf: () => ({ kind: "trail", trail, at: 0 }),
	};

	return compared(strand, CHECKOUT, [comparison], chosen);
}

/** The commit's file a line at a history start stands in. */
function startOf(trail: Trail, line: TrailLine): Place {
	const version = trail.versions[line.version];
	if (version.kind !== "start")
		throw new Error(`Line ${line.line} is at no history start`);

	return {
		kind: "commit",
		file: { commit: version.commit, path: version.path },
		line: line.line,
	};
}

/** The uncommitted change that made a line's version. */
function changeOf(trail: Trail, line: TrailLine): UncommittedChange {
	const version = trail.versions[line.version];
	if (version.kind !== "change")
		throw new Error(`No uncommitted change made line ${line.line}`);

	return { commit: null, change: version.change };
}

/** The step that takes a strand on to `place`, where its line reads the same. */
function moved(strand: Strand, place: Place): Step {
	return { events: [], ended: [], earlier: [{ ...strand, place }] };
}

function stopped(strand: Strand, by: Credit, reason: StopReason): Step {
	const stop: TraceStop = {
		kind: "stopped",
		by,
		line: strand.text,
		reason,
	};

	return {
		events: [stop],
		ended: strand.traced.map((traced) => [traced.character, stop]),
		earlier: [],
	};
}

/** One change's lines around a strand's line, as characters: the ones it
 *  removed and the ones it wrote, and where the strand's line starts among the
 *  written ones. */
interface Sides {
	readonly older: readonly Spot[];
	readonly newer: readonly Spot[];
	readonly start: number;
}

function sidesOf(
	older: readonly NumberedLine[],
	newer: readonly NumberedLine[],
	line: number,
): Sides {
	const newerSpots = spotsOf(newer);
	return {
		older: spotsOf(older),
		newer: newerSpots,
		start: newerSpots.findIndex((spot) => spot.line === line),
	};
}

/** What a change did around a strand's line against one version before it:
 *  where the trace compared them, the two sides, and where a strand stands on
 *  each older line, by its number. */
interface Comparison {
	readonly step: TraceStep;
	readonly sides: Sides;
	readonly placeOf: (line: number) => Place;
}

/** A comparison with how its sides align. */
interface Compared extends Comparison {
	readonly alignment: Alignment;
}

/** The step at a change `by` made, compared against each version before it in
 *  order, none where nothing stood before it, so it wrote every character. */
function compared(
	strand: Strand,
	by: Credit,
	comparisons: readonly Comparison[],
	chosen: readonly ChosenReading[],
): Step {
	if (comparisons.some(({ sides }) => tooLarge(sides)))
		return stopped(strand, by, "too_large");

	return judged(strand, by, underChoices(strand, by, comparisons, chosen));
}

function tooLarge({ older, newer }: Sides): boolean {
	return (older.length + 1) * (newer.length + 1) > ALIGNMENT_LIMIT;
}

/** A traced character and every fate one comparison could give it. */
interface Fated {
	readonly traced: Traced;
	/** Its place among the comparison's newer characters. */
	readonly newer: number;
	readonly fates: readonly Fate[];
}

/** Where a traced character goes across every comparison of a change: carried
 *  into the first version before it that some comparison settles it in, left
 *  open in the first comparison that leaves it so where none settles it, and
 *  otherwise written by the change. */
type Decision =
	| { readonly kind: "carried"; readonly comparison: number }
	| { readonly kind: "open"; readonly comparison: number }
	| { readonly kind: "written" };

const WRITTEN_DECISION: Decision = { kind: "written" };

/** How every comparison of a change fates the traced characters, and where
 *  each goes. */
interface Judgement {
	readonly fated: readonly (readonly Fated[])[];
	readonly decisions: readonly Decision[];
}

function judgementOf(strand: Strand, changes: readonly Compared[]): Judgement {
	const fated = changes.map((change) => fatedOf(strand, change));
	const decisions = strand.traced.map((_, character) =>
		decisionOf(fated.map((fates) => fates[character].fates)),
	);

	return { fated, decisions };
}

function decisionOf(fates: readonly (readonly Fate[])[]): Decision {
	const carried = fates.findIndex(
		(some) => some.length === 1 && some[0].kind === "carried",
	);
	if (carried >= 0) return { kind: "carried", comparison: carried };

	const open = fates.findIndex((some) => some.length > 1);
	if (open >= 0) return { kind: "open", comparison: open };

	return WRITTEN_DECISION;
}

/** The characters one comparison leaves open, of those the change leaves open
 *  there, in runs of characters that stand side by side. */
function openRuns(judgement: Judgement, comparison: number): Fated[][] {
	return runsOfAmbiguous(
		judgement.fated[comparison].filter((_, character) => {
			const decision = judgement.decisions[character];
			return decision.kind === "open" && decision.comparison === comparison;
		}),
	);
}

/** The comparisons aligned under each chosen reading of a possible match they
 *  leave, each aligned again after each reading of its own, and the matches
 *  the trace followed. */
interface Followed {
	readonly changes: readonly Compared[];
	readonly followed: readonly FollowedMatch[];
}

function underChoices(
	strand: Strand,
	by: Credit,
	comparisons: readonly Comparison[],
	chosen: readonly ChosenReading[],
): Followed {
	const pins = comparisons.map(() => new Map<number, Fate>());
	const followed: FollowedMatch[] = [];
	let changes: readonly Compared[] = comparisons.map((comparison) => ({
		...comparison,
		alignment: alignSides(comparison.sides, NO_PINS),
	}));
	for (const choice of chosen) {
		const at = changes.findIndex((change) =>
			sameStep(change.step, choice.match.step),
		);
		if (at < 0) continue;

		const pick = pickFor(choice, strand, by, changes, at);
		if (pick === undefined) continue;

		for (const [newer, fate] of pick.pins) pins[at].set(newer, fate);
		followed.push(pick.followed);
		const alignment = alignSides(changes[at].sides, pins[at]);
		changes = changes.with(at, { ...changes[at], alignment });
	}

	return { changes, followed };
}

function alignSides(sides: Sides, pins: Pins): Alignment {
	return align(textsOf(sides.older), textsOf(sides.newer), pins);
}

function sameStep(one: TraceStep, other: TraceStep): boolean {
	switch (one.kind) {
		case "commit":
			return (
				other.kind === "commit" &&
				other.commit === one.commit &&
				other.line === one.line
			);
		case "uncommitted":
			return (
				other.kind === "uncommitted" &&
				other.trailLine === one.trailLine &&
				other.below === one.below
			);
		case "checkout":
			return other.kind === "checkout";
	}
}

/** A chosen reading a comparison leaves open: the fate it gives each newer
 *  character it covers, by their place, and the match it follows. */
interface Pick {
	readonly pins: readonly (readonly [number, Fate])[];
	readonly followed: FollowedMatch;
}

function pickFor(
	choice: ChosenReading,
	strand: Strand,
	by: Credit,
	changes: readonly Compared[],
	at: number,
): Pick | undefined {
	const change = changes[at];
	const run = openRuns(judgementOf(strand, changes), at).find(
		(run) =>
			change.sides.newer[run[0].newer].from === choice.match.characters.from,
	);
	if (run === undefined) return undefined;

	const fate = run[0].fates.find((fate) =>
		sameReading(readingOf(fate, run, change.sides.older), choice.reading),
	);
	if (fate === undefined) return undefined;

	const { characters } = possibleMatch(run, by, strand.text, change);
	return {
		pins: pinsOf(fate, run),
		followed: {
			kind: "followed_match",
			by,
			line: strand.text,
			characters,
			choice,
		},
	};
}

/** The fates a reading gives the characters it covers: written gives each
 *  character of the run that fate, and earlier text carries each character it
 *  could have kept side by side from that text. */
function pinsOf(
	fate: Fate,
	run: readonly Fated[],
): (readonly [number, Fate])[] {
	if (fate.kind === "written")
		return run.map((character) => [character.newer, WRITTEN]);

	return run
		.slice(0, keptOf(fate, run))
		.map((character, offset) => [
			character.newer,
			{ kind: "carried", older: fate.older + offset },
		]);
}

function sameReading(one: Reading, other: Reading): boolean {
	if (one.kind === "written" || other.kind === "written")
		return one.kind === other.kind;

	return one.line === other.line && one.from === other.from;
}

function fatedOf(strand: Strand, change: Compared): Fated[] {
	return strand.traced.map((traced) => {
		const newer = change.sides.start + traced.at;
		return { traced, newer, fates: change.alignment.fates[newer] };
	});
}

function judged(
	strand: Strand,
	by: Credit,
	{ changes, followed }: Followed,
): Step {
	const judgement = judgementOf(strand, changes);
	const edit: TextEdit = {
		kind: "edit",
		by,
		line: strand.text,
		changes: textChanges(strand, changes, judgement),
	};
	const matches = changes.flatMap((change, at) =>
		openRuns(judgement, at).map((run) => ({
			run,
			match: possibleMatch(run, by, strand.text, change),
		})),
	);

	const ended: (readonly [number, TraceEnd])[] = [];
	strand.traced.forEach((traced, character) => {
		if (judgement.decisions[character].kind === "written")
			ended.push([traced.character, edit]);
	});
	for (const { run, match } of matches) {
		for (const character of run)
			ended.push([character.traced.character, match]);
	}

	return {
		events: [
			...(edit.changes.length > 0 ? [edit] : []),
			...followed,
			...matches.map(({ match }) => match),
		],
		ended,
		earlier: earlierStrands(changes, judgement),
	};
}

/** What the change did to the traced text, read against the first version
 *  before it, or one stretch it wrote where nothing stood before it. */
function textChanges(
	strand: Strand,
	changes: readonly Compared[],
	judgement: Judgement,
): TextChange[] {
	const [first] = changes;
	if (first === undefined) return [wroteAll(strand)];

	const settled = new Map<number, Fate>();
	judgement.fated[0].forEach((character, at) => {
		const decision = judgement.decisions[at];
		if (decision.kind === "written") settled.set(character.newer, WRITTEN);
		else if (decision.kind === "carried" && decision.comparison === 0)
			settled.set(character.newer, character.fates[0]);
	});

	return gapsOf(first).flatMap((gap) => changeIn(gap, settled, first));
}

/** The one stretch from the first traced character to the last, written where
 *  nothing stood. */
function wroteAll(strand: Strand): TextChange {
	const spots = spotsOf([{ number: 0, text: strand.text }]);
	const first = spots[strand.traced[0].at];
	const last = spots[strand.traced[strand.traced.length - 1].at];

	return { wrote: { from: first.from, to: last.to }, earlier: null };
}

/** A stretch of one best alignment between two carried pairs, or an end, which
 *  carries none of the older characters it holds nor the newer ones. */
interface Gap {
	readonly older: TextSpan;
	readonly newer: TextSpan;
}

interface TextSpan {
	readonly from: number;
	readonly to: number;
}

function gapsOf(change: Compared): Gap[] {
	const pairs = [
		[-1, -1],
		...change.alignment.carried,
		[change.sides.older.length, change.sides.newer.length],
	];

	return pairs.slice(1).map(([older, newer], at) => {
		const [olderBefore, newerBefore] = pairs[at];
		return {
			older: { from: olderBefore + 1, to: older },
			newer: { from: newerBefore + 1, to: newer },
		};
	});
}

/** What the change did to the traced text in `gap`: wrote traced characters
 *  there, or removed text from between two traced characters that it left
 *  side by side. */
function changeIn(
	gap: Gap,
	settled: ReadonlyMap<number, Fate>,
	change: Compared,
): TextChange[] {
	const { older, newer } = change.sides;
	const earlier = earlierText(older.slice(gap.older.from, gap.older.to));
	const written = range(gap.newer).filter(
		(at) => settled.get(at)?.kind === "written",
	);
	if (written.length > 0) {
		const from = newer[written[0]].from;
		const to = newer[written[written.length - 1]].to;
		return [{ wrote: { from, to }, earlier }];
	}

	const removedBetween =
		earlier !== null &&
		settled.get(gap.newer.from - 1)?.kind === "carried" &&
		settled.get(gap.newer.from)?.kind === "carried";
	if (!removedBetween) return [];

	const at = newer[gap.newer.from].from;
	return [{ wrote: { from: at, to: at }, earlier }];
}

function earlierText(spots: readonly Spot[]): EarlierText | null {
	const first = spots[0];
	if (first === undefined) return null;

	return {
		text: spots.map((spot) => spot.text).join(""),
		line: first.line,
		lineText: first.lineText,
		from: first.from,
	};
}

/** The traced characters the change left in more than one way, in runs of
 *  characters that stand side by side. */
function runsOfAmbiguous(fated: readonly Fated[]): Fated[][] {
	const runs: Fated[][] = [];
	for (const character of fated) {
		if (character.fates.length < 2) continue;

		const run = runs.at(-1);
		const last = run?.at(-1);
		if (run !== undefined && last?.newer === character.newer - 1)
			run.push(character);
		else runs.push([character]);
	}
	return runs;
}

/** The possible match of a run of characters, with a reading for each fate the
 *  change could have given its first character. */
function possibleMatch(
	run: readonly Fated[],
	by: Credit,
	line: string,
	change: Compared,
): PossibleMatch {
	const first = run[0];
	const last = run[run.length - 1];
	const { older, newer } = change.sides;

	return {
		kind: "possible_match",
		by,
		step: change.step,
		line,
		characters: {
			from: newer[first.newer].from,
			to: newer[last.newer].to,
		},
		readings: first.fates.map((fate) => readingOf(fate, run, older)),
	};
}

/** Where `fate` takes the run: written by the change, or the earlier text the
 *  run's characters could have stood in, as far as they could have kept
 *  standing side by side in it. */
function readingOf(
	fate: Fate,
	run: readonly Fated[],
	older: readonly Spot[],
): Reading {
	if (fate.kind === "written") return WRITTEN_READING;

	const length = keptOf(fate, run);
	const first = older[fate.older];
	return {
		kind: "earlier",
		line: first.line,
		lineText: first.lineText,
		from: first.from,
		to: older[fate.older + length - 1].to,
	};
}

const WRITTEN_READING: Reading = { kind: "written" };

/** How many of the run's characters, from its first, could have kept standing
 *  side by side in the earlier text `fate` carries the first from. */
function keptOf(fate: Carried, run: readonly Fated[]): number {
	const kept = run.findIndex(
		(character, offset) =>
			!character.fates.some(
				(other) =>
					other.kind === "carried" && other.older === fate.older + offset,
			),
	);

	return kept < 0 ? run.length : kept;
}

/** The strands that follow the characters the change carried, one for each
 *  line they stood on before it, by the comparison that carried them and then
 *  in the order of those lines. */
function earlierStrands(
	changes: readonly Compared[],
	judgement: Judgement,
): Strand[] {
	return changes.flatMap((change, at) => {
		const byLine = new Map<number, Strand>();
		judgement.fated[at].forEach((character, index) => {
			const decision = judgement.decisions[index];
			const [fate] = character.fates;
			if (
				decision.kind !== "carried" ||
				decision.comparison !== at ||
				fate.kind !== "carried"
			)
				return;

			const spot = change.sides.older[fate.older];
			const strand = byLine.get(spot.line) ?? {
				place: change.placeOf(spot.line),
				text: spot.lineText,
				traced: [],
			};
			byLine.set(spot.line, {
				...strand,
				traced: [
					...strand.traced,
					{ character: character.traced.character, at: spot.at },
				],
			});
		});
		return [...byLine.values()];
	});
}

function range(span: TextSpan): number[] {
	return Array.from({ length: span.to - span.from }, (_, at) => span.from + at);
}

function sideOf(
	hunk: DiffHunk,
	origin: "Add" | "Delete",
): readonly NumberedLine[] {
	return hunk.lines.flatMap((line) => {
		const number = origin === "Add" ? line.new_lineno : line.old_lineno;
		if (line.origin !== origin || number === null) return [];

		return [{ number, text: codeLine(line) }];
	});
}

function runsOf(
	characters: readonly Spot[],
	origins: readonly TraceEnd[],
): CharacterRun[] {
	const runs: CharacterRun[] = [];
	characters.forEach((character, index) => {
		const origin = origins[index];
		const last = runs.at(-1);
		if (last?.origin === origin)
			runs[runs.length - 1] = { text: last.text + character.text, origin };
		else runs.push({ text: character.text, origin });
	});
	return runs;
}

function textsOf(spots: readonly Spot[]): string[] {
	return spots.map((spot) => spot.text);
}

interface NumberedLine {
	readonly number: number;
	readonly text: string;
}

/** One character of a run of lines, as the reader sees one, or the break
 *  between two lines: the line it stands on, and where in it. */
interface Spot {
	readonly text: string;
	readonly line: number;
	readonly lineText: string;
	/** Where it starts and ends in the line, in UTF-16 code units. */
	readonly from: number;
	readonly to: number;
	/** Its place among the line's characters. */
	readonly at: number;
}

let segmenter: Intl.Segmenter | undefined;

/** The characters of `lines`, with a break between each line and the next. */
function spotsOf(lines: readonly NumberedLine[]): Spot[] {
	segmenter ??= new Intl.Segmenter(undefined, { granularity: "grapheme" });
	const graphemes = segmenter;

	return lines.flatMap((line, index) => {
		const spots = [...graphemes.segment(line.text)].map((segment, at) => ({
			text: segment.segment,
			line: line.number,
			lineText: line.text,
			from: segment.index,
			to: segment.index + segment.segment.length,
			at,
		}));
		if (index === lines.length - 1) return spots;

		const end = line.text.length;
		const lineBreak = {
			text: "\n",
			line: line.number,
			lineText: line.text,
			from: end,
			to: end,
			at: spots.length,
		};
		return [...spots, lineBreak];
	});
}

/** What one alignment does with a newer character: carries the older
 *  character at `older` into it, or writes it. */
type Fate = Carried | { readonly kind: "written" };

interface Carried {
	readonly kind: "carried";
	readonly older: number;
}

const WRITTEN: Fate = { kind: "written" };

/** Fates the reader chose for some newer characters, by their place, which
 *  every alignment gives them. */
type Pins = ReadonlyMap<number, Fate>;

const NO_PINS: Pins = new Map();

const ANY = -1;
const NONE = -2;

/** The steps an alignment may take, with every pinned fate kept. A pin that
 *  carries an older character into a newer one also keeps that older
 *  character from any other, since an alignment carries each once and in
 *  order. */
class Steps {
	/** For each newer character, the one older character it may carry, or
	 *  NONE, or ANY. */
	private readonly takes: Int32Array;

	constructor(
		private readonly older: readonly string[],
		private readonly newer: readonly string[],
		pins: Pins,
	) {
		this.takes = new Int32Array(newer.length).fill(ANY);
		for (const [newerAt, fate] of pins)
			this.takes[newerAt] = fate.kind === "carried" ? fate.older : NONE;
	}

	/** Whether the older character at `i` can be carried into the newer one at
	 *  `j`. */
	carries(i: number, j: number): boolean {
		return (
			this.older[i] === this.newer[j] &&
			(this.takes[j] === ANY || this.takes[j] === i)
		);
	}

	/** Whether the newer character at `j` can be written. */
	writes(j: number): boolean {
		return this.takes[j] === ANY || this.takes[j] === NONE;
	}
}

interface Alignment {
	/** Every fate some best alignment gives each newer character, the carried
	 *  ones in the older characters' order and then written. */
	readonly fates: readonly (readonly Fate[])[];
	/** The older and newer characters one best alignment carries, in order. */
	readonly carried: readonly (readonly [number, number])[];
}

const UNREACHED = -(2 ** 30);

/** The best alignments of `older` with `newer` that keep every pinned fate:
 *  those that carry the most characters, and of them, those that carry them in
 *  the fewest runs, as an edit tends to leave whole stretches of text as they
 *  were. */
function align(
	older: readonly string[],
	newer: readonly string[],
	pins: Pins,
): Alignment {
	const grid = gridOf(older, newer, new Steps(older, newer, pins));

	return { fates: fatesIn(grid), carried: onePathThrough(grid) };
}

/** The scores of the ways to align two runs of characters, one cell for each
 *  place a way can stand: after the first `i` older characters and the first
 *  `j` newer ones. Carrying a character scores `carry`, and starting a run of
 *  carried characters costs one, so a way that carries more characters always
 *  scores higher, whatever its runs. */
interface Grid {
	readonly older: readonly string[];
	readonly newer: readonly string[];
	readonly steps: Steps;
	readonly width: number;
	readonly carry: number;
	/** The best score of a way into each cell whose last step carried no
	 *  character, and of one whose last step carried one. */
	readonly toApart: Int32Array;
	readonly toCarried: Int32Array;
	/** The best score of a way on from each cell after a step that carried no
	 *  character, and after one that carried one. */
	readonly fromApart: Int32Array;
	readonly fromCarried: Int32Array;
	/** The score of the best alignments. */
	readonly best: number;
}

function gridOf(
	older: readonly string[],
	newer: readonly string[],
	steps: Steps,
): Grid {
	const width = newer.length + 1;
	const cells = (older.length + 1) * width;
	const carry = Math.min(older.length, newer.length) + 1;

	const toApart = new Int32Array(cells).fill(UNREACHED);
	const toCarried = new Int32Array(cells).fill(UNREACHED);
	toApart[0] = 0;
	for (let i = 0; i <= older.length; i++) {
		for (let j = 0; j <= newer.length; j++) {
			const cell = i * width + j;
			if (i > 0)
				toApart[cell] = Math.max(
					toApart[cell],
					toApart[cell - width],
					toCarried[cell - width],
				);
			if (j > 0 && steps.writes(j - 1))
				toApart[cell] = Math.max(
					toApart[cell],
					toApart[cell - 1],
					toCarried[cell - 1],
				);
			if (i > 0 && j > 0 && steps.carries(i - 1, j - 1)) {
				const diagonal = cell - width - 1;
				toCarried[cell] = Math.max(
					toApart[diagonal] + carry - 1,
					toCarried[diagonal] + carry,
				);
			}
		}
	}

	const fromApart = new Int32Array(cells);
	const fromCarried = new Int32Array(cells);
	for (let i = older.length; i >= 0; i--) {
		for (let j = newer.length; j >= 0; j--) {
			const cell = i * width + j;
			let apart = i === older.length && j === newer.length ? 0 : UNREACHED;
			if (i < older.length) apart = Math.max(apart, fromApart[cell + width]);
			if (j < newer.length && steps.writes(j))
				apart = Math.max(apart, fromApart[cell + 1]);
			let paired = UNREACHED;
			if (i < older.length && j < newer.length && steps.carries(i, j))
				paired = fromCarried[cell + width + 1] + carry;
			fromApart[cell] = Math.max(apart, paired - 1);
			fromCarried[cell] = Math.max(apart, paired);
		}
	}

	return {
		older,
		newer,
		steps,
		width,
		carry,
		toApart,
		toCarried,
		fromApart,
		fromCarried,
		best: fromApart[0],
	};
}

/** Every fate some best alignment gives each newer character. */
function fatesIn(grid: Grid): Fate[][] {
	const { older, steps, width, carry } = grid;
	const { toApart, toCarried, fromApart, fromCarried } = grid;

	return grid.newer.map((_, j) => {
		const found: Fate[] = [];
		let written = false;
		for (let i = 0; i <= older.length; i++) {
			const cell = i * width + j;
			const reached = Math.max(toApart[cell], toCarried[cell]);
			if (steps.writes(j) && reached + fromApart[cell + 1] === grid.best)
				written = true;
			if (i === older.length || !steps.carries(i, j)) continue;

			const carried = Math.max(
				toApart[cell] + carry - 1,
				toCarried[cell] + carry,
			);
			if (carried + fromCarried[cell + width + 1] === grid.best)
				found.push({ kind: "carried", older: i });
		}
		return written ? [...found, WRITTEN] : found;
	});
}

/** The pairs one best alignment carries: at each step it carries a character
 *  where a best alignment can, or else passes a newer character, or else an
 *  older one, so each carried character comes from the first place in the
 *  older text a best alignment allows. */
function onePathThrough(grid: Grid): [number, number][] {
	const { older, newer, steps, width, carry, fromApart, fromCarried, best } =
		grid;
	const carried: [number, number][] = [];
	let i = 0;
	let j = 0;
	let score = 0;
	let carrying = false;
	while (i < older.length || j < newer.length) {
		const cell = i * width + j;
		const pairs = i < older.length && j < newer.length && steps.carries(i, j);
		const paired = score + carry - (carrying ? 0 : 1);
		if (pairs && paired + fromCarried[cell + width + 1] === best) {
			carried.push([i, j]);
			i++;
			j++;
			score = paired;
			carrying = true;
		} else if (
			j < newer.length &&
			steps.writes(j) &&
			score + fromApart[cell + 1] === best
		) {
			j++;
			carrying = false;
		} else {
			i++;
			carrying = false;
		}
	}

	return carried;
}
