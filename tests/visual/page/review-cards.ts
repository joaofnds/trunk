interface DrawnLine {
	readonly number: number;
	readonly bottom: number;
	readonly edge: HTMLElement | null | undefined;
}

export function readRangeCards(viewport: Element) {
	const lines = drawnLines(viewport);
	const cards = Array.from(
		viewport.querySelectorAll<HTMLElement>(
			"article[data-thread-id][aria-label]",
		),
	);

	return cards.map((card, index) => {
		const { top } = card.getBoundingClientRect();
		const line = lines.findLast(({ bottom }) => bottom <= top + 1);
		const expected = line && topBelow(line, cards[index - 1]);
		const traced = lines.filter(
			({ edge }) =>
				edge != null &&
				edge.dataset.rangeEdge === card.dataset.threadId &&
				isDrawn(edge),
		);
		const lastEdge = traced.at(-1)?.edge;
		const rail = railOf(card);

		return {
			scope: card.getAttribute("aria-label"),
			underLine: line?.number,
			adjacent: expected !== undefined && isNear(top, expected),
			tracedLines: traced.map(({ number }) => number),
			sharesEdge:
				lastEdge != null && rail !== null && continues(lastEdge, rail),
			folded: card.querySelector('[aria-label="Expand thread"]') !== null,
		};
	});
}

export function edgeMeetsCard(card: Element, lines: number): boolean {
	const viewport = card.closest('[data-testid="diff-viewport"]');
	const threadId = card.getAttribute("data-thread-id");
	const rail = railOf(card);
	if (!viewport || !threadId || !rail) return false;

	const segments = Array.from(
		viewport.querySelectorAll(`[data-range-edge="${CSS.escape(threadId)}"]`),
	);
	const last = segments.at(-1);

	return (
		segments.length === lines &&
		last !== undefined &&
		continues(last, rail) &&
		isUnbroken(segments, rail) &&
		railSpansCard(rail, card) &&
		staysOnAfterSide(last, rail, card) &&
		getComputedStyle(card).borderInlineStartWidth === "0px"
	);
}

export function readTail(viewport: Element, latest: string) {
	const surface = viewport.querySelector('[data-testid="diff-surface"]');
	const reply = Array.from(
		viewport.querySelectorAll('[data-message-text="reply"]'),
	).find((message) => message.textContent?.trim() === latest);
	const composer = viewport.querySelector('textarea[aria-label="Reply"]');
	const isReachable = (target: Element | null | undefined) =>
		target != null &&
		surface !== null &&
		[surface, viewport].every((frame) => isWithin(target, frame)) &&
		isOnTop(target);

	return {
		latestReply: isReachable(reply),
		composer: isReachable(composer),
		scrollable: viewport.scrollHeight > viewport.clientHeight,
	};
}

function drawnLines(viewport: Element): DrawnLine[] {
	return Array.from(
		viewport.querySelectorAll("[data-diff-line][data-line-index]"),
		(line) => ({
			number: Number(
				line.querySelector("[data-range-column]:last-child")?.textContent,
			),
			bottom: line.getBoundingClientRect().bottom,
			edge: line.parentElement?.querySelector<HTMLElement>("[data-range-edge]"),
		}),
	);
}

function topBelow(line: DrawnLine, previous: HTMLElement | undefined): number {
	const above = previous?.getBoundingClientRect();
	const group = previous?.parentElement;
	if (!above || !group || above.top < line.bottom - 1) return line.bottom;

	return (
		above.bottom + Number.parseFloat(getComputedStyle(group).paddingBlockEnd)
	);
}

function railOf(card: Element): Element | null {
	const thread = card.closest('[data-testid="range-thread"]');

	return thread?.querySelector("[data-rail]") ?? null;
}

function isDrawn(element: Element): boolean {
	const { width, height } = element.getBoundingClientRect();
	const { visibility, opacity } = getComputedStyle(element);

	return width > 0 && height > 0 && visibility === "visible" && opacity !== "0";
}

function continues(edge: Element, rail: Element): boolean {
	return (
		isNear(edge.getBoundingClientRect().x, rail.getBoundingClientRect().x) &&
		getComputedStyle(edge).borderInlineStartColor ===
			getComputedStyle(rail).borderInlineStartColor
	);
}

function isUnbroken(segments: readonly Element[], rail: Element): boolean {
	const boxes = [...segments, rail].map((part) => part.getBoundingClientRect());
	const stroke = rail.getBoundingClientRect();

	return boxes
		.slice(0, -1)
		.every(
			(box, index) =>
				box.height > 0 &&
				isNear(box.x, stroke.x) &&
				isNear(box.bottom, boxes[index + 1].top),
		);
}

function railSpansCard(rail: Element, card: Element): boolean {
	const stroke = rail.getBoundingClientRect();
	const frame = card.getBoundingClientRect();

	return (
		isNear(stroke.top, frame.top) &&
		isNear(stroke.bottom, frame.bottom) &&
		isNear(stroke.right, frame.x)
	);
}

function staysOnAfterSide(edge: Element, rail: Element, card: Element) {
	const after = edge
		.closest("[data-range-row]")
		?.querySelector('[data-side="new"]')
		?.getBoundingClientRect();
	if (!after) return true;

	return (
		rail.getBoundingClientRect().x >= after.x &&
		card.getBoundingClientRect().right <= after.right
	);
}

function isWithin(target: Element, frame: Element): boolean {
	const box = target.getBoundingClientRect();
	const bounds = frame.getBoundingClientRect();

	return (
		box.top >= bounds.top &&
		box.bottom <= bounds.bottom &&
		box.left >= bounds.left &&
		box.right <= bounds.right
	);
}

function isOnTop(target: Element): boolean {
	const { left, top, width, height } = target.getBoundingClientRect();
	return target.contains(
		document.elementFromPoint(left + width / 2, top + height / 2),
	);
}

function isNear(a: number, b: number): boolean {
	return Math.abs(a - b) < 1;
}
