const VIEWPORT_MARGIN = 6;
const TRIGGER_GAP = 6;

interface Size {
	readonly width: number;
	readonly height: number;
}

/** Where a tooltip goes in the window. */
interface TooltipPlace {
	readonly left: number;
	readonly top: number;
	/** The room a tooltip too tall for the window scrolls in, or null for one
	 *  that fits. */
	readonly maxHeight: number | null;
}

/** Under the trigger, or above it when the space below runs out. */
export function tooltipPlace(
	trigger: DOMRect,
	{ tooltip, viewport }: { readonly tooltip: Size; readonly viewport: Size },
): TooltipPlace {
	const left = clampedLeft(trigger, {
		tooltipWidth: tooltip.width,
		viewportWidth: viewport.width,
	});
	const below = viewport.height - VIEWPORT_MARGIN - trigger.bottom;
	const above = trigger.top - VIEWPORT_MARGIN;
	const needed = tooltip.height + TRIGGER_GAP;
	const opensBelow = needed <= below || (needed > above && below >= above);

	const available = Math.max(0, opensBelow ? below : above);
	if (needed > available) {
		// It touches the trigger so the pointer can enter it.
		const height = Math.min(tooltip.height, available);
		const top = opensBelow ? trigger.bottom : trigger.top - height;
		return { left, top, maxHeight: available };
	}

	const top = opensBelow ? trigger.bottom + TRIGGER_GAP : trigger.top - needed;
	return { left, top, maxHeight: null };
}

/** Centers a tooltip under its trigger, as far as neither edge of the window
 *  cuts it. */
function clampedLeft(
	trigger: { left: number; width: number },
	{
		tooltipWidth,
		viewportWidth,
	}: { readonly tooltipWidth: number; readonly viewportWidth: number },
): number {
	const centered = trigger.left + trigger.width / 2 - tooltipWidth / 2;
	const maxLeft = viewportWidth - tooltipWidth - VIEWPORT_MARGIN;
	return Math.max(VIEWPORT_MARGIN, Math.min(centered, maxLeft));
}
