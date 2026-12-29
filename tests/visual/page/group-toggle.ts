const SAMPLED = [0.125, 0.25, 0.375, 0.5, 0.625, 0.75, 0.825, 0.9, 0.95];

const TABS_START_WITHIN_MS = 5000;

/** Folds or unfolds the group beside `neighbor` one step at a time and reads the
 *  strip at each step, which a driver outside the page cannot do between frames. */
export function measureGroupToggle(neighbor: Element, movingTabs: number) {
	return GroupToggle.beside(neighbor, movingTabs).measure();
}

export async function clickAndHoldTabs(
	button: HTMLElement | SVGElement,
	movingTabs: number,
): Promise<void> {
	const strip = document.querySelector('[role="tablist"]');
	if (!strip) throw new Error("The page must show a tab strip.");

	const held = tabsMoving(strip, movingTabs, holdHalfway);
	button.dispatchEvent(new MouseEvent("click", { bubbles: true }));
	await held;
}

type HeldMotions = Map<Animation, number>;

interface GroupParts {
	readonly strip: Element;
	readonly chip: Element;
	readonly head: Element;
}

interface TabFolder {
	readonly name: string;
	readonly clipped: boolean;
}

interface TabLabel {
	readonly folder: TabFolder | undefined;
	readonly width: number;
	readonly start: number;
	readonly textOverflow: string;
	readonly partial: boolean;
	readonly softEdge: boolean;
	readonly opacity: number;
}

interface GroupPlaces {
	readonly position: number;
	readonly neighborWidth: number;
	readonly chipWidth: number;
	readonly anchor: number;
}

interface GroupSample extends GroupPlaces {
	readonly labels: readonly TabLabel[];
	readonly stripRight: number;
	readonly railStartsAtChip: boolean;
}

class GroupToggle {
	private readonly strip: Element;
	private readonly chip: Element;
	private readonly head: Element;
	private readonly expanding: boolean;
	private readonly still = matchMedia(
		"(prefers-reduced-motion: reduce)",
	).matches;
	private readonly held: HeldMotions = new Map();

	private constructor(
		{ strip, chip, head }: GroupParts,
		private readonly neighbor: Element,
		private readonly movingTabs: number,
	) {
		this.strip = strip;
		this.chip = chip;
		this.head = head;
		this.expanding = chip.getAttribute("aria-expanded") === "false";
	}

	static beside(neighbor: Element, movingTabs: number): GroupToggle {
		const strip = neighbor.closest('[role="tablist"]');
		const chip = strip?.querySelector("button[aria-expanded]");
		const head = chip?.closest("[data-slot-key]");
		if (!strip || !chip || !head) {
			throw new Error("The group and the tab beside it must be visible.");
		}

		return new GroupToggle({ strip, chip, head }, neighbor, movingTabs);
	}

	async measure() {
		const resting = this.places();
		const restingLabels = this.labels();

		await this.startAndHoldHalfway();
		const midway = this.places().position;
		const pressed = await this.positionOncePressed();
		const animated = this.motions().length > 0;
		const railConnected = this.railReachesFirstTab();
		const samples = await this.sample();
		await this.finish();

		return {
			resting,
			midway,
			pressed,
			animated,
			railConnected,
			samples,
			settled: this.places(),
			openLabels: this.expanding ? this.labels() : restingLabels,
			duration: this.duration(),
		};
	}

	private async startAndHoldHalfway(): Promise<void> {
		const held = this.still
			? undefined
			: tabsMoving(this.strip, this.movingTabs, (tab) =>
					this.hold(holdHalfway(tab)),
				);
		this.chip.dispatchEvent(
			new MouseEvent("click", { bubbles: true, detail: 1 }),
		);
		await held;
		await this.nextPaint();
		if (this.still) return;

		this.hold(holdHalfway(this.chip, { subtree: true }));
		await this.nextPaint();
	}

	private hold(motions: HeldMotions): void {
		for (const [motion, duration] of motions) this.held.set(motion, duration);
	}

	private async positionOncePressed(): Promise<number> {
		const pointer = { isPrimary: true, bubbles: true, pointerId: 91 };
		this.chip.dispatchEvent(new PointerEvent("pointerdown", pointer));
		await this.nextPaint();
		const { position } = this.places();
		window.dispatchEvent(new PointerEvent("pointerup", pointer));
		await this.nextPaint();

		return position;
	}

	private async sample(): Promise<GroupSample[]> {
		const samples: GroupSample[] = [];
		for (const share of SAMPLED) {
			const elapsed = this.duration() * (this.expanding ? share : 1 - share);
			for (const [motion, duration] of this.held) {
				motion.currentTime = Math.min(elapsed, duration);
			}
			await this.nextPaint();
			samples.push({
				...this.places(),
				labels: this.labels(),
				stripRight: this.strip.getBoundingClientRect().right,
				railStartsAtChip: this.railStartsAtChip(),
			});
		}

		return this.expanding ? samples : samples.reverse();
	}

	private async finish(): Promise<void> {
		for (const motion of this.held.keys()) motion.finish();
		while (this.motions().some(ends)) await this.nextPaint();
	}

	private places(): GroupPlaces {
		return {
			position: this.neighbor.getBoundingClientRect().left,
			neighborWidth: this.neighbor.getBoundingClientRect().width,
			chipWidth: this.chip.getBoundingClientRect().width,
			anchor: this.head.getBoundingClientRect().left,
		};
	}

	private labels(): TabLabel[] {
		return Array.from(
			this.strip.querySelectorAll('[data-group] [data-testid="tab-name"]'),
			(text) => readLabel(text, this.strip),
		);
	}

	private duration(): number {
		return Math.max(0, ...this.held.values());
	}

	private motions(): Animation[] {
		return this.strip.getAnimations({ subtree: true });
	}

	private railReachesFirstTab(): boolean {
		const first = this.strip.querySelector('[data-kind="tab"][data-group]');
		if (first === null) return false;

		const gap =
			this.head.getBoundingClientRect().right -
			first.getBoundingClientRect().left;

		return (
			getComputedStyle(this.head).backgroundImage !== "none" &&
			Math.abs(gap) < 1
		);
	}

	private railStartsAtChip(): boolean {
		const { backgroundImage, backgroundSize } = getComputedStyle(this.head);
		return backgroundImage !== "none" && backgroundSize.startsWith("100%");
	}

	/** The strip answers a new size from its own ResizeObserver. The browser tells
	 *  one made later last, so the strip has scrolled by the time this one hears. */
	private nextPaint(): Promise<void> {
		return new Promise((resolve) => {
			const sizes = new ResizeObserver(() => {
				sizes.disconnect();
				requestAnimationFrame(() => resolve());
			});
			sizes.observe(this.strip);
		});
	}
}

async function tabsMoving(
	strip: Element,
	count: number,
	started: (tab: Element) => void,
): Promise<void> {
	const all = Promise.withResolvers<void>();
	const listening = new AbortController();
	let moving = 0;
	const onStart = ({ target }: Event) => {
		if (!(target instanceof Element) || !target.matches('[data-kind="tab"]')) {
			return;
		}

		queueMicrotask(() => {
			started(target);
			moving++;
			if (moving === count) all.resolve();
		});
	};
	for (const event of ["introstart", "outrostart"]) {
		strip.addEventListener(event, onStart, {
			capture: true,
			signal: listening.signal,
		});
	}
	const deadline = setTimeout(
		() => all.reject(new Error(`${moving} of ${count} tabs started to move.`)),
		TABS_START_WITHIN_MS,
	);

	try {
		await all.promise;
	} finally {
		clearTimeout(deadline);
		listening.abort();
	}
}

function holdHalfway(
	element: Element,
	options?: GetAnimationsOptions,
): HeldMotions {
	const held: HeldMotions = new Map();
	for (const motion of element.getAnimations(options)) {
		const duration = motion.effect?.getTiming().duration;
		if (typeof duration !== "number" || duration <= 0) continue;

		motion.pause();
		motion.currentTime = duration / 2;
		held.set(motion, duration);
	}

	return held;
}

/** A spinner's motion never ends, so nothing waits for it. */
function ends(motion: Animation): boolean {
	return (
		motion.effect?.getComputedTiming().iterations !== Number.POSITIVE_INFINITY
	);
}

function readLabel(text: Element, strip: Element): TabLabel {
	const viewport = text.getBoundingClientRect();
	const range = document.createRange();
	range.selectNodeContents(text);
	const glyphs = range.getBoundingClientRect();
	const style = getComputedStyle(text);

	return {
		folder: readFolder(text),
		width: viewport.width,
		start: glyphs.left - viewport.left,
		textOverflow: style.textOverflow,
		partial: viewport.width > 0 && viewport.right < glyphs.right - 1,
		softEdge: fadesOut(style),
		opacity: opacityWithin(text, strip),
	};
}

function readFolder(text: Element): TabFolder | undefined {
	const folder = text.parentElement?.querySelector(
		'[data-testid="tab-ancestor"]',
	);
	if (!folder) return undefined;

	return {
		name: folder.textContent,
		clipped: folder.scrollWidth > folder.clientWidth,
	};
}

function fadesOut({ maskImage, textOverflow }: CSSStyleDeclaration): boolean {
	return (
		maskImage.startsWith("linear-gradient(") &&
		/transparent|rgba\([^)]*,\s*0\)/.test(maskImage) &&
		textOverflow === "clip"
	);
}

function opacityWithin(element: Element, strip: Element): number {
	let opacity = 1;
	let node: Element | null = element;
	while (node && node !== strip) {
		opacity *= Number(getComputedStyle(node).opacity);
		node = node.parentElement;
	}

	return opacity;
}
