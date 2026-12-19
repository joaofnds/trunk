import { codeLine } from "./diff-utils.js";
import type {
	Change,
	FileAtCommit,
	FileChange,
	FileHistories,
	FollowedLine,
} from "./file-history.js";
import { gitPathArgument } from "./file-status.js";
import type { LineAuthor, LineAuthors } from "./line-author.js";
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

/** Text selected on one line of a file as one commit holds it. */
export interface SelectedText extends SelectedCharacters {
	readonly file: FileAtCommit;
}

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

/** A commit that wrote some of the traced characters, or removed text from
 *  between two of them, on the line as it left it. */
export interface TextEdit {
	readonly kind: "edit";
	readonly author: LineAuthor;
	readonly line: string;
	readonly changes: readonly TextChange[];
}

/** One way the characters of a possible match could have come about: from text
 *  that stood on a line before the commit, or written by the commit. */
export type Reading =
	| {
			readonly kind: "earlier";
			readonly line: number;
			readonly lineText: string;
			readonly from: number;
			readonly to: number;
	  }
	| { readonly kind: "written" };

/** Characters a commit's change could have left in more than one way, so the
 *  trace stops there rather than choose one. */
export interface PossibleMatch {
	readonly kind: "possible_match";
	readonly author: LineAuthor;
	readonly line: string;
	readonly characters: TextRange;
	readonly readings: readonly Reading[];
}

/** Why the trace of some characters stopped short of the commit that wrote
 *  them: the history ends at a shallow clone's edge, the change is too large to
 *  compare, or git's diff of the commit does not hold the line blame named. */
export type StopReason = "history_ends" | "too_large" | "unmatched";

export interface TraceStop {
	readonly kind: "stopped";
	readonly author: LineAuthor;
	/** The line the trace stopped on, as the commit left it. */
	readonly line: string;
	readonly reason: StopReason;
}

/** What the trace met at one commit. */
export type TraceEvent = TextEdit | PossibleMatch | TraceStop;

/** Adjacent selected characters whose trace ended on the same event: the edit
 *  that wrote them, a possible match, or a stop. */
export interface CharacterRun {
	readonly text: string;
	readonly origin: TraceEvent;
}

export interface CharacterHistory {
	/** The selected text, in order, in runs of characters with one origin. */
	readonly runs: readonly CharacterRun[];
	/** What the trace met, the newest commit first. */
	readonly events: readonly TraceEvent[];
}

/** The commits the trace met, newest first and each once, as a file's history
 *  lists them, with the lines the trace followed through each. */
export function changesOf(history: CharacterHistory): readonly FileChange[] {
	return [...eventsByCommit(history).values()].map(changeMet);
}

/** What the trace met at each commit, keyed by the commit's SHA, the newest
 *  commit first. */
export function eventsByCommit(
	history: CharacterHistory,
): ReadonlyMap<string, readonly TraceEvent[]> {
	const byCommit = new Map<string, TraceEvent[]>();
	for (const event of history.events) {
		const met = byCommit.get(event.author.commit);
		if (met === undefined) byCommit.set(event.author.commit, [event]);
		else met.push(event);
	}

	return byCommit;
}

function changeMet(events: readonly TraceEvent[]): FileChange {
	const { author } = events[0];
	return {
		commit: author.commit,
		summary: author.summary,
		authorName: author.name,
		authorTime: author.time,
		path: author.sourcePath,
		change: changeMadeBy(author),
		lines: linesMet(events),
	};
}

function changeMadeBy(author: LineAuthor): Change {
	if (author.before === null)
		return author.boundary ? { kind: "edited" } : { kind: "added" };
	if (author.before.path !== author.sourcePath)
		return { kind: "renamed", oldPath: author.before.path, edited: true };
	return { kind: "edited" };
}

function linesMet(events: readonly TraceEvent[]): readonly FollowedLine[] {
	const lines = new Map<number, FollowedLine>();
	for (const { author, line } of events)
		lines.set(author.sourceLine, {
			number: author.sourceLine,
			text: line,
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

/** The history of each character of `selected`, back through the changes to
 *  its line to the commit that wrote it. */
export async function traceCharacters(
	selected: SelectedText,
	sources: TraceSources,
): Promise<CharacterHistory> {
	const characters = spotsOf([
		{ number: selected.line, text: selected.text },
	]).filter((spot) => spot.from < selected.to && spot.to > selected.from);
	if (characters.length === 0) return { runs: [], events: [] };

	const origins: TraceEvent[] = [];
	const events: TraceEvent[] = [];

	let strands: readonly Strand[] = [
		{
			file: selected.file,
			line: selected.line,
			text: selected.text,
			traced: characters.map((spot, character) => ({
				character,
				at: spot.at,
			})),
		},
	];
	while (strands.length > 0) {
		const steps = await Promise.all(
			strands.map((strand) => stepBack(strand, sources)),
		);
		for (const step of steps) {
			events.push(...step.events);
			for (const [character, origin] of step.ended) origins[character] = origin;
		}
		strands = steps.flatMap((step) => step.earlier);
	}

	return {
		runs: runsOf(characters, origins),
		events: events.toSorted((a, b) => b.author.time - a.author.time),
	};
}

/** Selected characters the trace follows on one line of one version of the
 *  file, each by its place in the selection and its place in the line. */
interface Strand {
	readonly file: FileAtCommit;
	readonly line: number;
	readonly text: string;
	readonly traced: readonly Traced[];
}

interface Traced {
	/** Its place among the selected characters. */
	readonly character: number;
	/** Its place among the characters of the strand's line. */
	readonly at: number;
}

/** What the trace met at the commit that last changed a strand's line: the
 *  events, the one each character's trace ended on there, and the strands to
 *  follow into the file before the commit. */
interface Step {
	readonly events: readonly TraceEvent[];
	readonly ended: readonly (readonly [number, TraceEvent])[];
	readonly earlier: readonly Strand[];
}

async function stepBack(strand: Strand, sources: TraceSources): Promise<Step> {
	const author = await lastChangeOf(strand, sources.authors);
	if (author.boundary) return stopped(strand, author, "history_ends");

	const before = author.before;
	if (before === null) return created(strand, author);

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

	const older = spotsOf(sideOf(hunk, "Delete"));
	const newer = spotsOf(sideOf(hunk, "Add"));
	if ((older.length + 1) * (newer.length + 1) > ALIGNMENT_LIMIT)
		return stopped(strand, author, "too_large");

	const alignment = align(
		older.map((spot) => spot.text),
		newer.map((spot) => spot.text),
	);
	const start = newer.findIndex((spot) => spot.line === author.sourceLine);

	return compared(strand, author, before, { older, newer, alignment, start });
}

async function lastChangeOf(
	strand: Strand,
	authors: LineAuthors,
): Promise<LineAuthor> {
	const [change] = await authors.authorsOf({
		rev: { type: "commit", oid: strand.file.commit },
		path: gitPathArgument(strand.file.path),
		first: strand.line,
		last: strand.line,
	});
	if (change === undefined || change.commit === null)
		throw new NoCommitBlamed(strand.line);

	return change;
}

function stopped(strand: Strand, author: LineAuthor, reason: StopReason): Step {
	const stop: TraceStop = {
		kind: "stopped",
		author,
		line: strand.text,
		reason,
	};

	return {
		events: [stop],
		ended: strand.traced.map((traced) => [traced.character, stop]),
		earlier: [],
	};
}

/** The step at the commit that added the file, which wrote every character. */
function created(strand: Strand, author: LineAuthor): Step {
	const spots = spotsOf([{ number: strand.line, text: strand.text }]);
	const first = spots[strand.traced[0].at];
	const last = spots[strand.traced[strand.traced.length - 1].at];
	const edit: TextEdit = {
		kind: "edit",
		author,
		line: strand.text,
		changes: [{ wrote: { from: first.from, to: last.to }, earlier: null }],
	};

	return {
		events: [edit],
		ended: strand.traced.map((traced) => [traced.character, edit]),
		earlier: [],
	};
}

/** One commit's change around a strand's line: the lines it removed and the
 *  ones it wrote, as characters, how they align, and where the strand's line
 *  starts among the written ones. */
interface Compared {
	readonly older: readonly Spot[];
	readonly newer: readonly Spot[];
	readonly alignment: Alignment;
	readonly start: number;
}

/** A traced character and every fate the change could have given it. */
interface Fated {
	readonly traced: Traced;
	/** Its place among the change's newer characters. */
	readonly newer: number;
	readonly fates: readonly Fate[];
}

function compared(
	strand: Strand,
	author: LineAuthor,
	before: FileAtCommit,
	change: Compared,
): Step {
	const fated = strand.traced.map((traced) => {
		const newer = change.start + traced.at;
		return { traced, newer, fates: change.alignment.fates[newer] };
	});
	const settled = new Map(
		fated
			.filter((character) => character.fates.length === 1)
			.map((character) => [character.newer, character.fates[0]]),
	);

	const changes = gapsOf(change).flatMap((gap) =>
		changeIn(gap, settled, change),
	);
	const edit: TextEdit = { kind: "edit", author, line: strand.text, changes };
	const matches = runsOfAmbiguous(fated).map((run) => ({
		run,
		match: possibleMatch(run, author, strand.text, change),
	}));

	const ended: (readonly [number, TraceEvent])[] = [];
	for (const character of fated) {
		if (settled.get(character.newer)?.kind === "written")
			ended.push([character.traced.character, edit]);
	}
	for (const { run, match } of matches) {
		for (const character of run)
			ended.push([character.traced.character, match]);
	}

	return {
		events: [
			...(changes.length > 0 ? [edit] : []),
			...matches.map(({ match }) => match),
		],
		ended,
		earlier: earlierStrands(fated, before, change.older),
	};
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
		[change.older.length, change.newer.length],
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
	const earlier = earlierText(change.older.slice(gap.older.from, gap.older.to));
	const written = range(gap.newer).filter(
		(newer) => settled.get(newer)?.kind === "written",
	);
	if (written.length > 0) {
		const from = change.newer[written[0]].from;
		const to = change.newer[written[written.length - 1]].to;
		return [{ wrote: { from, to }, earlier }];
	}

	const removedBetween =
		earlier !== null &&
		settled.get(gap.newer.from - 1)?.kind === "carried" &&
		settled.get(gap.newer.from)?.kind === "carried";
	if (!removedBetween) return [];

	const at = change.newer[gap.newer.from].from;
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
	author: LineAuthor,
	line: string,
	change: Compared,
): PossibleMatch {
	const first = run[0];
	const last = run[run.length - 1];

	return {
		kind: "possible_match",
		author,
		line,
		characters: {
			from: change.newer[first.newer].from,
			to: change.newer[last.newer].to,
		},
		readings: first.fates.map((fate) => readingOf(fate, run, change.older)),
	};
}

/** Where `fate` takes the run: written by the commit, or the earlier text the
 *  run's characters could have stood in, as far as they could have kept
 *  standing side by side in it. */
function readingOf(
	fate: Fate,
	run: readonly Fated[],
	older: readonly Spot[],
): Reading {
	if (fate.kind === "written") return WRITTEN_READING;

	const kept = run.findIndex(
		(character, offset) =>
			!character.fates.some(
				(other) =>
					other.kind === "carried" && other.older === fate.older + offset,
			),
	);
	const length = kept < 0 ? run.length : kept;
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

/** The strands that follow the characters the change carried, one for each
 *  line they stood on before it, in the order of those lines. */
function earlierStrands(
	fated: readonly Fated[],
	before: FileAtCommit,
	older: readonly Spot[],
): Strand[] {
	const byLine = new Map<number, Strand>();
	for (const character of fated) {
		const [fate] = character.fates;
		if (character.fates.length !== 1 || fate.kind !== "carried") continue;

		const spot = older[fate.older];
		const strand = byLine.get(spot.line) ?? {
			file: before,
			line: spot.line,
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
	}
	return [...byLine.values()];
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
	origins: readonly TraceEvent[],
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
type Fate =
	| { readonly kind: "carried"; readonly older: number }
	| { readonly kind: "written" };

const WRITTEN: Fate = { kind: "written" };

interface Alignment {
	/** Every fate some best alignment gives each newer character, the carried
	 *  ones in the older characters' order and then written. */
	readonly fates: readonly (readonly Fate[])[];
	/** The older and newer characters one best alignment carries, in order. */
	readonly carried: readonly (readonly [number, number])[];
}

const UNREACHED = -(2 ** 30);

/** The best alignments of `older` with `newer`: those that carry the most
 *  characters, and of them, those that carry them in the fewest runs, as an
 *  edit tends to leave whole stretches of text as they were. */
function align(older: readonly string[], newer: readonly string[]): Alignment {
	const grid = gridOf(older, newer);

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

function gridOf(older: readonly string[], newer: readonly string[]): Grid {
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
			if (j > 0)
				toApart[cell] = Math.max(
					toApart[cell],
					toApart[cell - 1],
					toCarried[cell - 1],
				);
			if (i > 0 && j > 0 && older[i - 1] === newer[j - 1]) {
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
			if (j < newer.length) apart = Math.max(apart, fromApart[cell + 1]);
			let paired = UNREACHED;
			if (i < older.length && j < newer.length && older[i] === newer[j])
				paired = fromCarried[cell + width + 1] + carry;
			fromApart[cell] = Math.max(apart, paired - 1);
			fromCarried[cell] = Math.max(apart, paired);
		}
	}

	return {
		older,
		newer,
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
	const { older, width, carry, toApart, toCarried, fromApart, fromCarried } =
		grid;

	return grid.newer.map((character, j) => {
		const found: Fate[] = [];
		let written = false;
		for (let i = 0; i <= older.length; i++) {
			const cell = i * width + j;
			const reached = Math.max(toApart[cell], toCarried[cell]);
			if (reached + fromApart[cell + 1] === grid.best) written = true;
			if (i === older.length || older[i] !== character) continue;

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
	const { older, newer, width, carry, fromApart, fromCarried, best } = grid;
	const carried: [number, number][] = [];
	let i = 0;
	let j = 0;
	let score = 0;
	let carrying = false;
	while (i < older.length || j < newer.length) {
		const cell = i * width + j;
		const pairs = i < older.length && j < newer.length && older[i] === newer[j];
		const paired = score + carry - (carrying ? 0 : 1);
		if (pairs && paired + fromCarried[cell + width + 1] === best) {
			carried.push([i, j]);
			i++;
			j++;
			score = paired;
			carrying = true;
		} else if (j < newer.length && score + fromApart[cell + 1] === best) {
			j++;
			carrying = false;
		} else {
			i++;
			carrying = false;
		}
	}

	return carried;
}
