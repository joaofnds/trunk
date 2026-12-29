const CONTROLS =
	"button, input, textarea, select, summary, a[href], [tabindex]";

/** Each element under `root` that draws the browser's own focus ring, which
 *  WebKit computes as an `auto` outline. */
export function browserRings(root: Element): string[] {
	return [root, ...root.querySelectorAll("*")]
		.filter((element) => getComputedStyle(element).outlineStyle === "auto")
		.map((element) => `${nameOf(element)} draws the browser's ring on load`);
}

export class FocusWalk {
	readonly misdrawn: string[] = [];
	cameBackRound = false;

	private readonly reached = new Set<Element>();
	private readonly resting: ReadonlyMap<Element, string>;

	private constructor(private readonly root: Element) {
		this.resting = new Map(
			[root, ...root.querySelectorAll("*")].map((element) => [
				element,
				markOf(getComputedStyle(element)),
			]),
		);
	}

	static start(root: Element): FocusWalk {
		if (document.activeElement instanceof HTMLElement) {
			document.activeElement.blur();
		}

		const walk = new FocusWalk(root);
		document.addEventListener("focusin", () =>
			walk.visit(document.activeElement),
		);

		return walk;
	}

	unreached(): string[] {
		return Array.from(this.root.querySelectorAll<HTMLElement>(CONTROLS))
			.filter(
				(element) =>
					element.tabIndex >= 0 &&
					!element.matches(":disabled") &&
					!isBesideTheChosen(element) &&
					element.closest("[inert]") === null &&
					element.checkVisibility() &&
					!this.reached.has(element),
			)
			.map((element) => `${nameOf(element)} is never reached`);
	}

	private visit(focused: Element | null): void {
		if (
			focused === null ||
			focused === document.body ||
			this.reached.has(focused)
		) {
			this.cameBackRound = true;
			return;
		}

		this.reached.add(focused);
		const fault = this.faultAt(focused);
		if (fault !== undefined) this.misdrawn.push(`${nameOf(focused)} ${fault}`);
	}

	private faultAt(focused: Element): string | undefined {
		const drawn = this.changedAround(focused);
		if (drawn.some(({ outlineStyle }) => outlineStyle === "auto")) {
			return "draws the browser's ring";
		}

		const ringed = drawn.some((style) => this.isRing(style));
		if (focused.matches(":read-write")) {
			return this.faultInField(focused, ringed);
		}

		if (ringed) return undefined;

		const others = drawn.map(markOf).join("; ");

		return `draws no accent ring${others && `, only ${others}`}`;
	}

	private faultInField(field: Element, ringed: boolean): string | undefined {
		if (ringed) {
			return "rings a field the user types into, which shows the focus by its caret";
		}

		const framed = this.resting
			.get(field)
			?.includes(this.tone("--color-field-border"));
		const stepped = getComputedStyle(field).boxShadow.includes(
			this.tone("--color-border-control"),
		);

		return framed && !stepped
			? "keeps its resting frame while it has the focus"
			: undefined;
	}

	private changedAround(focused: Element): CSSStyleDeclaration[] {
		const section = focused.closest("section") ?? this.root;
		return [section, ...section.querySelectorAll("*")]
			.map((element) => ({ element, style: getComputedStyle(element) }))
			.filter(
				({ element, style }) => this.resting.get(element) !== markOf(style),
			)
			.map(({ style }) => style);
	}

	private isRing(style: CSSStyleDeclaration): boolean {
		const accent = this.tone("--color-accent");
		return (
			(style.outlineStyle === "solid" &&
				style.outlineWidth === "2px" &&
				style.outlineColor === accent) ||
			style.boxShadow.includes(accent) ||
			style.backgroundColor === this.tone("--color-selected-row-key")
		);
	}

	private tone(role: string): string {
		const probe = this.root.appendChild(document.createElement("span"));
		probe.style.color = `var(${role})`;
		const { color } = getComputedStyle(probe);
		probe.remove();

		return color;
	}
}

/** Tab stops at a set of radios once, at the chosen one. */
function isBesideTheChosen(element: Element): boolean {
	return (
		element instanceof HTMLInputElement &&
		element.type === "radio" &&
		!element.checked &&
		document.querySelector(
			`input[type=radio][name="${CSS.escape(element.name)}"]:checked`,
		) !== null
	);
}

function markOf(style: CSSStyleDeclaration): string {
	return `${style.outlineStyle} ${style.outlineWidth} ${style.outlineColor} ${style.boxShadow} ${style.backgroundColor}`;
}

function nameOf(element: Element): string {
	const role = element.getAttribute("role");
	const label =
		element.getAttribute("aria-label") ??
		element.textContent?.trim().slice(0, 40);

	return `<${element.localName}${role === null ? "" : ` role=${role}`}> "${label}"`;
}
