import {
	existsSync,
	mkdirSync,
	readdirSync,
	readFileSync,
	writeFileSync,
} from "node:fs";
import { join } from "node:path";
import { expect } from "vitest";
import { ROW_HEIGHT } from "../../../lib/chrome-heights.js";
import type { GraphResponse } from "../../../lib/command-replies.js";
import { GRAPH_DOTS, GRAPH_LANES, GRAPH_PILLS } from "../graph-layers.js";
import { LIST_VIEWPORT } from "../list-parts.js";
import { openGraph } from "../open-graph.js";
import { repliesShown } from "../replies-shown.js";
import { RepositoryReadHost } from "../repository-read-host.js";
import {
	stubVirtualListLayout,
	UNSCROLLED_VIEWPORT_HEIGHT,
} from "../virtual-list-layout.js";

export interface LayoutExport {
	readonly wipCount: number;
	readonly layout: Omit<GraphResponse, "revision" | "checked">;
}

const EXPORTS_DIR = join(
	process.cwd(),
	"src-tauri/git/graph-corpus/goldens/exports",
);

function exportNames(): string[] {
	return readdirSync(EXPORTS_DIR)
		.filter((name) => name.endsWith(".json"))
		.map((name) => name.slice(0, -".json".length))
		.sort();
}

export function loadExport(name: string): LayoutExport {
	return JSON.parse(readFileSync(join(EXPORTS_DIR, `${name}.json`), "utf8"));
}

async function flushRound(): Promise<void> {
	await repliesShown();
}

async function flush(): Promise<void> {
	for (let i = 0; i < 3; i++) {
		await flushRound();
	}
}

interface MountedGraph {
	readonly svg: SVGSVGElement;
	readonly unmount: () => void;
}

async function renderGraph(fixture: LayoutExport, wipCount: number) {
	const host = RepositoryReadHost.untilTestEnds();
	host.seedResponse("get_commit_graph", {
		...fixture.layout,
		revision: 1,
		is_current: true,
	});

	const rendered = openGraph({ repoPath: "/fixture", wipCount });

	await flush();

	return rendered;
}

export async function mountGraph(
	fixture: LayoutExport,
	wipCount = 0,
): Promise<MountedGraph> {
	// Tall enough for every row of every fixture. In a shorter viewport the list renders
	// the rows in view and its buffer, and a golden of that looks right and is cut short.
	stubVirtualListLayout({ viewportHeight: UNSCROLLED_VIEWPORT_HEIGHT });
	const { container, unmount } = await renderGraph(fixture, wipCount);

	const expectedRows = fixture.layout.commits.length + (wipCount > 0 ? 1 : 0);
	const svg = await settledOverlay(container, expectedRows);

	return { svg, unmount };
}

// Under machine load the fixed flush above can return while the overlay is still
// mid-render. Capturing then diffs a truncated SVG against the golden, and in
// accept mode would commit one. Wait for the row count the mount's own inputs
// imply, and make a persistent shortfall its own failure.
const SETTLE_ROUNDS = 25;

async function settledOverlay(
	container: HTMLElement,
	expectedRows: number,
): Promise<SVGSVGElement> {
	for (let round = 0; round < SETTLE_ROUNDS; round++) {
		const svg = overlaySvg(container);
		if (svg && dots(svg).length >= expectedRows) return svg;

		await flushRound();
	}

	const svg = overlaySvg(container);
	if (!svg) {
		throw new Error("no graph overlay <svg> rendered");
	}

	throw new Error(
		`graph overlay truncated: expected ${expectedRows} rows, rendered ${dots(svg).length} after ${SETTLE_ROUNDS} settle rounds`,
	);
}

function overlaySvg(container: HTMLElement): SVGSVGElement | null {
	const layer = container.querySelector(`${GRAPH_DOTS}, ${GRAPH_PILLS}`);
	return layer?.closest("svg") ?? null;
}

/** A scrolled mount needs more rows than `VirtualList`'s buffer plus its
 *  viewport, or a scroll test passes from any scroll position. The tallest
 *  committed fixture has 30, so these are built here and committed nowhere.
 *
 *  `stashRows` marks rows the overlay draws as a `<rect>`, whose row centre is
 *  not in `cy`, so a window mixing both shapes proves a coordinate reader
 *  handles each. */
export function tallFixture(
	rows: number,
	stashRows: readonly number[] = [],
): LayoutExport {
	const seed = loadExport("lane-13-tall-linear");
	const [tip] = seed.layout.commits;

	const oidOf = (row: number) => `${row}`.padStart(40, "0");
	const commits = Array.from({ length: rows }, (_, row) => {
		const isRoot = row === rows - 1;

		return {
			...tip,
			oid: oidOf(row),
			short_oid: oidOf(row).slice(0, 7),
			summary: `tall ${rows - row}`,
			body: null,
			author_timestamp: tip.author_timestamp - row * 86_400,
			parent_oids: isRoot ? [] : [oidOf(row + 1)],
			// The root has no parent to draw a connection to. Inheriting the tip's
			// straight edge would leave an edge pointing at a commit the fixture
			// does not contain, which the seed's own root does not do.
			edges: isRoot ? [] : tip.edges,
			refs: row === 0 ? tip.refs : [],
			is_head: row === 0,
			is_branch_tip: row === 0,
			is_stash: stashRows.includes(row),
		};
	});

	return {
		wipCount: 0,
		layout: { ...seed.layout, commits },
	};
}

interface ScrolledGraphOptions {
	/** Shorter than the fixture's content, so the list scrolls and culls. */
	readonly viewportHeight: number;
	/** Defaults to `ROW_HEIGHT`, which the component also falls back to when it
	 *  never measures. A test that proves the measurement ran has to ask for
	 *  another height. */
	readonly rowHeight?: number;
	readonly wipCount?: number;
}

interface ScrolledGraph {
	readonly svg: SVGSVGElement;
	readonly rowHeight: () => number;
	readonly scrollTo: (top: number) => Promise<void>;
}

/**
 * The graph behind a viewport shorter than its own content: the state the render
 * goldens cannot reach, because every one of them mounts tall enough to fit the
 * whole fixture and so never leaves `visibleStart` 0.
 */
export async function mountScrolledGraph(
	fixture: LayoutExport,
	options: ScrolledGraphOptions,
): Promise<ScrolledGraph> {
	const { viewportHeight, rowHeight = ROW_HEIGHT, wipCount = 0 } = options;
	stubVirtualListLayout({ viewportHeight, rowHeight });

	const { container } = await renderGraph(fixture, wipCount);

	const viewport = container.querySelector<HTMLElement>(LIST_VIEWPORT);
	if (!viewport) throw new Error("no virtual list viewport rendered");

	const svg = await settledScrolledOverlay(container);

	return {
		svg,
		rowHeight: () => overlayRowHeight(svg),
		scrollTo: (top: number) => settledScroll(container, viewport, top),
	};
}

/** Asks again each round, because `CommitGraph` scrolls itself to the HEAD row
 *  once per mount, after an early scroll lands.
 *
 *  It waits for rest, never for a value: a non-zero first row and an overlay
 *  height that two rounds in a row agree on. The list moves its window before
 *  its own measurement lands, so the position alone returns too early. Waiting
 *  for the height the caller asked for would turn a wrong height into this
 *  helper's timeout, never a failed `expect`. */
async function settledScroll(
	container: HTMLElement,
	viewport: HTMLElement,
	scrollTop: number,
): Promise<void> {
	let settled: number | null = null;

	for (let round = 0; round < SETTLE_ROUNDS; round++) {
		viewport.scrollTop = scrollTop;
		viewport.dispatchEvent(new Event("scroll"));
		await flushRound();

		const start = renderedStart(container);
		const painted = paintedRowHeight(container);
		if (
			start !== null &&
			start > 0 &&
			painted !== null &&
			painted === settled
		) {
			return;
		}

		settled = painted;
	}

	throw new Error(
		`the scrolled render never came to rest at ${scrollTop}px: first row ` +
			`${renderedStart(container)}, overlay row height ` +
			`${paintedRowHeight(container)}, wanted a non-zero first row at a ` +
			`height two consecutive rounds agree on, after ${SETTLE_ROUNDS} rounds`,
	);
}

/**
 * The row height the overlay is currently painted at, or null while it holds
 * too few dots to measure or is mid-render with uneven spacing.
 *
 * This is the quantity the row-height test asserts on, which is why the settle
 * above waits for it rather than for the window's position.
 */
function paintedRowHeight(container: HTMLElement): number | null {
	const svg = overlaySvg(container);
	if (!svg) return null;

	try {
		return overlayRowHeight(svg);
	} catch {
		return null;
	}
}

function renderedStart(container: HTMLElement): number | null {
	const first = container.querySelector<HTMLElement>("[data-original-index]");
	const start = Number.parseInt(first?.dataset.originalIndex ?? "", 10);

	return Number.isFinite(start) ? start : null;
}

/**
 * A scrolled mount cannot wait on the fixture's full row count the way
 * `mountGraph` does, since culling that count away is the point. Wait for the overlay
 * to hold any row at all, and let the assertions say what the window should be.
 */
async function settledScrolledOverlay(
	container: HTMLElement,
): Promise<SVGSVGElement> {
	for (let round = 0; round < SETTLE_ROUNDS; round++) {
		const svg = overlaySvg(container);
		if (svg && dots(svg).length > 0) return svg;

		await flushRound();
	}
	throw new Error("graph overlay rendered no rows");
}

/** The gap between consecutive dots, read from the painted output. A row's
 *  `getBoundingClientRect` would hand back the stub's own answer, and the item
 *  layer's offsets sum mostly unmeasured rows, which hide a wrong measurement
 *  behind the estimate. */
function overlayRowHeight(svg: SVGSVGElement): number {
	const centres = dots(svg).map(rowCentre);
	if (centres.length < 2) {
		throw new Error("need two dots to measure the row gap");
	}

	const gaps = new Set(centres.slice(1).map((y, i) => y - centres[i]));
	if (gaps.size !== 1) {
		throw new Error(`dots are unevenly spaced: ${Array.from(gaps).join(", ")}`);
	}

	return Array.from(gaps)[0];
}

/**
 * Each dot's row index, read back from where the overlay painted it.
 *
 * The divisor is the height the overlay is actually drawn at, not `ROW_HEIGHT`.
 * `CommitGraph` paints `cy` from the height `VirtualList` measured, so a mount at
 * any other row height would make a constant divisor report indices scaled by the
 * ratio between the two, such as row 80 read back as row 97 at a 34px mount.
 */
export function dotRows(svg: SVGSVGElement): number[] {
	const rowHeight = overlayRowHeight(svg);

	return dots(svg).map((dot) =>
		Math.round((rowCentre(dot) - rowHeight / 2) / rowHeight),
	);
}

/** A circle carries its centre in `cy`, but a stash is a `<rect>` whose `y` is
 *  the top edge, one dot radius above it. The WIP ring has no centre attribute,
 *  and a scrolled window at rest never holds it. */
function rowCentre(dot: Element): number {
	if (dot.tagName === "rect") {
		const top = Number.parseFloat(dot.getAttribute("y") ?? "");
		const height = Number.parseFloat(dot.getAttribute("height") ?? "");
		return top + height / 2;
	}

	if (dot.tagName === "circle") {
		return Number.parseFloat(dot.getAttribute("cy") ?? "");
	}

	throw new Error(`no row centre to read off a <${dot.tagName}>`);
}

export function dots(svg: SVGSVGElement): Element[] {
	return Array.from(svg.querySelector(GRAPH_DOTS)?.children ?? []);
}

export function shapeOf(dot: Element) {
	return {
		element: dot.tagName,
		fill: dot.getAttribute("fill"),
		dash: dot.getAttribute("stroke-dasharray"),
		strokeWidth: dot.getAttribute("stroke-width"),
	};
}

export function pillTexts(svg: SVGSVGElement): string[] {
	return Array.from(
		svg.querySelectorAll(`${GRAPH_PILLS} foreignObject > span`),
	).map((label) => label.textContent?.trim() ?? "");
}

export function laneOffset(svg: SVGSVGElement): number {
	const transform =
		svg.querySelector(GRAPH_DOTS)?.getAttribute("transform") ?? "";

	return Number(/translate\((-?[\d.]+),/.exec(transform)?.[1]);
}

export function dashedPaths(svg: SVGSVGElement): Element[] {
	return Array.from(
		svg.querySelectorAll(`${GRAPH_LANES} path[stroke-dasharray="3 3"]`),
	);
}

function serializeSvg(root: SVGSVGElement): string {
	const lines: string[] = [];
	serializeInto(root, 0, lines, true);

	return `${lines.join("\n")}\n`;
}

function serializeInto(
	element: Element,
	depth: number,
	lines: string[],
	isRoot: boolean,
): void {
	const indent = "  ".repeat(depth);
	const attributes = Array.from(element.attributes)
		.map((attribute) => `${attribute.name}="${attribute.value}"`)
		.sort()
		.join(" ");

	const open = attributes
		? `<${element.tagName} ${attributes}>`
		: `<${element.tagName}>`;
	lines.push(indent + open);
	if (!isRoot && element.tagName === "svg") return;

	for (const child of element.childNodes) {
		if (child.nodeType === Node.ELEMENT_NODE) {
			serializeInto(child as Element, depth + 1, lines, false);
			continue;
		}

		const text = child.nodeType === Node.TEXT_NODE && child.textContent?.trim();
		if (text) lines.push(`${indent}  "${text}"`);
	}
}

interface RenderVariant {
	readonly name: string;
	readonly fixture: LayoutExport;
	readonly wipCount: number;
	readonly rows: number;
}

function wipVariant(name: string, fixture: LayoutExport, wipCount: number) {
	return {
		name: `${name}.wip`,
		fixture,
		wipCount,
		rows: fixture.layout.commits.length + 1,
	};
}

/** Renders taken at a `wipCount` the fixture's own worktree does not report,
 *  because no dirty fixture reaches these shapes: a row in the WIP row's own
 *  column, which splits the dashed WIP connection. */
const EXTRA_WIP_VARIANTS: [name: string, wipCount: number][] = [
	["lane-01-behind-only", 1],
	["stash-14-merge-tip", 1],
];

export function renderVariants(): RenderVariant[] {
	const extra = EXTRA_WIP_VARIANTS.map(([name, wipCount]) =>
		wipVariant(name, loadExport(name), wipCount),
	);

	const variants = exportNames().flatMap((name) => {
		const fixture = loadExport(name);
		const clean = {
			name,
			fixture,
			wipCount: 0,
			rows: fixture.layout.commits.length,
		};

		if (fixture.wipCount === 0) return [clean];

		return [clean, wipVariant(name, fixture, fixture.wipCount)];
	});

	return [...variants, ...extra].sort((a, b) => a.name.localeCompare(b.name));
}

interface RenderedGraph {
	readonly dotCount: number;
	readonly markup: string;
}

const rendered = new Map<string, Promise<RenderedGraph>>();

export function renderVariant(variant: RenderVariant): Promise<RenderedGraph> {
	const cached = rendered.get(variant.name);
	if (cached) return cached;

	const pending = mountGraph(variant.fixture, variant.wipCount).then(
		({ svg, unmount }) => {
			const captured = {
				dotCount: dots(svg).length,
				markup: serializeSvg(svg),
			};
			unmount();

			return captured;
		},
	);

	rendered.set(variant.name, pending);

	return pending;
}

const GOLDENS_DIR = join(process.cwd(), "src/__tests__/goldens/graph-render");

// Set by `just graph-accept`, never by an ordinary test recipe. `vitest -u` cannot
// reach these: they are plain files, not vitest snapshots.
const ACCEPT_VAR = "TRUNK_ACCEPT_GRAPH_GOLDENS";

const ACCEPT_HINT =
	"A red graph golden is a suspected defect, not a stale artifact. Investigate first. " +
	'If the new render is genuinely intended, accept it with `just graph-accept "<reason>"`, ' +
	"which records the reason in docs/commit-graph-changelog.md. " +
	"Never set TRUNK_ACCEPT_GRAPH_GOLDENS by hand, and accept only at the user's explicit direction.";

export function goldenNames(): string[] {
	return readdirSync(GOLDENS_DIR)
		.filter((name) => name.endsWith(".txt"))
		.map((name) => name.slice(0, -".txt".length))
		.sort();
}

export function expectMatchesGolden(name: string, markup: string): void {
	const path = join(GOLDENS_DIR, `${name}.txt`);

	if (process.env[ACCEPT_VAR] !== undefined) {
		mkdirSync(GOLDENS_DIR, { recursive: true });
		writeFileSync(path, markup);
		return;
	}

	if (!existsSync(path)) {
		throw new Error(
			`no render golden committed for ${name}.\n\n${ACCEPT_HINT}`,
		);
	}

	const golden = readFileSync(path, "utf8");
	expect(withoutStyleScopes(markup), ACCEPT_HINT).toBe(
		withoutStyleScopes(golden),
	);
}

/** Svelte scopes a component's styles with a class hashed from its file's path,
 *  so with the class compared, a drawing moved unchanged into another file would
 *  read as a different one. */
function withoutStyleScopes(markup: string): string {
	return markup.replace(/ ?\bsvelte-[a-z0-9]+\b/g, "");
}
