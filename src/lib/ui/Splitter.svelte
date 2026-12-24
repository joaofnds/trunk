<script lang="ts" module>
export type SplitterVariant = "pane" | "column" | "column-leading" | "bar";
</script>

<script lang="ts">
import type { HTMLAttributes } from "svelte/elements";
import { keyChord } from "../keyboard.js";

type Orientation = "horizontal" | "vertical";

interface Shared
	extends Omit<
		HTMLAttributes<HTMLDivElement>,
		| "class"
		| "style"
		| "role"
		| "tabindex"
		| "aria-orientation"
		| "aria-valuenow"
		| "aria-valuemin"
		| "aria-valuemax"
		| "onkeydown"
		| "ontoggle"
	> {
	/** `pane` is the strip between two panes laid side by side, `column` the
	 *  one over the trailing edge of a table's header cell and `column-leading`
	 *  the one over its leading edge, all moving left and right; `bar` is the
	 *  strip across a panel, between two parts stacked in it, moving up and
	 *  down. */
	readonly variant: SplitterVariant;
}

interface Moving extends Shared {
	readonly fixed?: false;
	readonly "aria-label": string;
	/** The size in pixels of what it resizes, and the limits that size moves
	 *  between. Leave `max` unset where nothing caps it. */
	readonly value: number;
	readonly min: number;
	readonly max?: number | undefined;
	/** An arrow key moved it by this many pixels along its axis, positive to
	 *  the right or down. The caller resizes through the limits its drag has. */
	readonly onstep: (delta: number) => void;
	readonly ontoggle?: never;
}

/** A pane's strip that can also close the pane it resizes. */
interface ClosingPane extends Omit<Moving, "variant" | "ontoggle"> {
	readonly variant: "pane";
	/** Enter closes the pane, or reopens it at the width it had. */
	readonly ontoggle: () => void;
}

/** The same strip where nothing can be resized for now: a line between two
 *  parts, and no control. */
interface Fixed extends Shared {
	readonly fixed: true;
	readonly value?: never;
	readonly min?: never;
	readonly max?: never;
	readonly onstep?: never;
	readonly ontoggle?: never;
}

type Props = ClosingPane | Moving | Fixed;

let {
	variant,
	fixed = false,
	value,
	min,
	max,
	onstep,
	ontoggle,
	...rest
}: Props = $props();

const STEP = 8;

const ORIENTATIONS: Record<SplitterVariant, Orientation> = {
	pane: "horizontal",
	column: "horizontal",
	"column-leading": "horizontal",
	bar: "vertical",
};

const DIRECTIONS: Record<Orientation, Partial<Record<string, number>>> = {
	horizontal: { ArrowLeft: -1, ArrowRight: 1 },
	vertical: { ArrowUp: -1, ArrowDown: 1 },
};

const VARIANTS: Record<SplitterVariant, string> = {
	pane: "splitter-pane w-1 shrink-0",
	column: "splitter-column absolute inset-y-0 -right-1 z-1 w-2",
	"column-leading": "splitter-column absolute inset-y-0 -left-1 z-1 w-2",
	bar: "splitter-bar h-1 shrink-0",
};

const CURSORS: Record<Orientation, string> = {
	horizontal: "cursor-col-resize",
	vertical: "cursor-row-resize",
};

const FOCUS =
	"focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent";

function wholePixels(size: number | undefined) {
	return size === undefined ? undefined : Math.round(size);
}

function answerKey(event: KeyboardEvent) {
	if (ontoggle && keyChord(event) === "Enter") {
		event.preventDefault();
		event.stopPropagation();
		if (!event.repeat) ontoggle();
		return;
	}

	const direction = DIRECTIONS[ORIENTATIONS[variant]][event.key];
	if (direction === undefined) return;

	event.preventDefault();
	event.stopPropagation();
	onstep?.(direction * STEP);
}
</script>

<!--
	The handle between two things that share a width or a height. Its caller
	starts the drag from the press it passes through, resizes by the step an
	arrow key reports, and closes or reopens its pane on Enter where it can.
	The focus ring is drawn inside the strip. A column's handle straddles the
	edge between two header cells, so the cell that holds it must not clip
	what leaves it.
-->
{#if fixed}
	<div class={VARIANTS[variant]} {...rest}></div>
{:else}
	<div
		role="slider"
		tabindex="0"
		aria-orientation={ORIENTATIONS[variant]}
		aria-valuenow={wholePixels(value)}
		aria-valuemin={wholePixels(min)}
		aria-valuemax={wholePixels(max)}
		class={[VARIANTS[variant], CURSORS[ORIENTATIONS[variant]], FOCUS]}
		onkeydown={answerKey}
		{...rest}
	></div>
{/if}

<style>
.splitter-pane,
.splitter-column,
.splitter-bar {
	transition: background 0.15s;
}
@media (prefers-reduced-motion: reduce) {
	.splitter-pane,
	.splitter-column,
	.splitter-bar {
		transition: none;
	}
}
/* A 1px line down the middle of a handle sits on a half pixel. Drawn as
   gradient stops at 1.5px, a 1x display paints it in broken segments; a
   background positioned at the centre is snapped to a whole pixel instead. */
.splitter-pane,
.splitter-column {
	background-position: center;
	background-repeat: no-repeat;
	background-image: linear-gradient(
		var(--color-border-strong),
		var(--color-border-strong)
	);
}
.splitter-pane {
	background-size: 1px 100%;
}
/* A column's divider is a short tick centred in the gutter between two
   labels, the way a macOS list header draws it, and runs the header's full
   height only under the pointer. */
.splitter-column {
	background-size: 1px calc(100% - 2 * var(--space-2));
}
.splitter-pane[role="slider"]:hover,
.splitter-column[role="slider"]:hover {
	background-image: linear-gradient(
		var(--color-text-muted),
		var(--color-text-muted)
	);
	background-size: 2px 100%;
}
.splitter-bar {
	background: linear-gradient(
		to bottom,
		transparent 1px,
		var(--color-border) 1px,
		var(--color-border) 2px,
		transparent 2px
	);
}
</style>
