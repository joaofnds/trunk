import { join } from "node:path";
import { describe, expect, it } from "vitest";
import {
	accentStateClasses,
	accentStateRules,
} from "./__tests__/helpers/markup-guards/accent-states.js";
import { actions } from "./__tests__/helpers/markup-guards/actions.js";
import { boxlessTooltips } from "./__tests__/helpers/markup-guards/boxless-tooltips.js";
import { caretColors } from "./__tests__/helpers/markup-guards/caret-colors.js";
import { classOffences } from "./__tests__/helpers/markup-guards/class-offences.js";
import { disabledFades } from "./__tests__/helpers/markup-guards/disabled-fades.js";
import { disabledText } from "./__tests__/helpers/markup-guards/disabled-text.js";
import {
	isolatedFrontCuts,
	strayFrontCuts,
} from "./__tests__/helpers/markup-guards/front-cuts.js";
import { handDrawnBanners } from "./__tests__/helpers/markup-guards/hand-drawn-banners.js";
import { handPlacedCancels } from "./__tests__/helpers/markup-guards/hand-placed-cancels.js";
import { handSetBars } from "./__tests__/helpers/markup-guards/hand-set-bars.js";
import { handSetType } from "./__tests__/helpers/markup-guards/hand-set-type.js";
import {
	bareHtmlTags,
	markupSinks,
} from "./__tests__/helpers/markup-guards/html-tags.js";
import {
	handDrawnFolds,
	offScaleGlyphs,
	sizedInsideTheirOwner,
	typedSymbols,
	unsizedGlyphs,
} from "./__tests__/helpers/markup-guards/icons.js";
import { lateStatusRegions } from "./__tests__/helpers/markup-guards/late-status-regions.js";
import { looseScrollers } from "./__tests__/helpers/markup-guards/loose-scrollers.js";
import { nativeTitles } from "./__tests__/helpers/markup-guards/native-titles.js";
import {
	oneEdgeClasses,
	oneEdgeRules,
} from "./__tests__/helpers/markup-guards/one-edge-bars.js";
import { raisedShadows } from "./__tests__/helpers/markup-guards/raised-shadows.js";
import { rawControls } from "./__tests__/helpers/markup-guards/raw-controls.js";
import { rawProperties } from "./__tests__/helpers/markup-guards/raw-properties.js";
import { repeatingTooltips } from "./__tests__/helpers/markup-guards/repeating-tooltips.js";
import { resetRepeats } from "./__tests__/helpers/markup-guards/reset-repeats.js";
import {
	restyledPrimitives,
	unlayeredRestyles,
} from "./__tests__/helpers/markup-guards/restyled-primitives.js";
import {
	borderedBarRules,
	borderedBars,
} from "./__tests__/helpers/markup-guards/ruled-bars.js";
import { scrollingCuts } from "./__tests__/helpers/markup-guards/scrolling-cuts.js";
import { scrollingListFocus } from "./__tests__/helpers/markup-guards/scrolling-list-focus.js";
import { handDrawnShowMore } from "./__tests__/helpers/markup-guards/show-more.js";
import {
	callers,
	components,
	root,
	sourceOf,
	stylesheets,
	stylesOf,
} from "./__tests__/helpers/markup-guards/source-files.js";
import { staticStyleDirectives } from "./__tests__/helpers/markup-guards/static-styles.js";
import { textareasOnLabelLeading } from "./__tests__/helpers/markup-guards/textarea-leading.js";
import { unchangedLets } from "./__tests__/helpers/markup-guards/unchanged-lets.js";
import {
	movesWithoutReducedForm,
	ungatedTransitions,
} from "./__tests__/helpers/markup-guards/ungated-motion.js";
import { unnamedWidgets } from "./__tests__/helpers/markup-guards/unnamed-widgets.js";
import { utilityRules } from "./__tests__/helpers/markup-guards/utility-rules.js";
import { layeredInForeignObjects } from "./__tests__/helpers/markup-guards/webkit-layers.js";
import { windowPresses } from "./__tests__/helpers/markup-guards/window-presses.js";
import {
	greyedByWork,
	spinningKeyframes,
	underWayLabels,
} from "./__tests__/helpers/markup-guards/work-under-way.js";

describe("markup classes", () => {
	it.each(components)(
		"%s gives a textarea on a text step a leading of its own (docs/design-system.md, Tokens)",
		(file) => {
			expect(textareasOnLabelLeading(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s names only utilities or classes a stylesheet, script or test vouches for (docs/design-system.md, Tokens)",
		(file) => {
			expect(classOffences(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s puts a static value in a stylesheet rule, not a style directive (docs/design-system.md, Guards)",
		(file) => {
			expect(staticStyleDirectives(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s takes a text size and weight from a utility or a token, never from a style directive (docs/design-system.md, Guards)",
		(file) => {
			expect(handSetType(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s injects only the HTML the backend sanitized, read by markup (src/lib/markup.ts)",
		(file) => {
			const source = sourceOf(file);

			expect(bareHtmlTags(file, { source })).toEqual([]);
			expect(markupSinks(source)).toEqual([]);
		},
	);

	// Something else on the same element sets the same property: a rule outside a
	// layer, which a utility loses to, or in `Row` a utility, which it only ties.
	const SETTLED: Record<string, readonly string[]> = {
		"components/diff/CodeLine.svelte": [".diff-line-add", ".diff-line-delete"],
		"components/diff/DiffLineText.svelte": [".word-add", ".word-delete"],
		"components/diff/RenderedBlock.svelte": [".markdown-body"],
		"components/review/MessageText.svelte": [
			".message-text",
			".message-text-dimmed",
		],
		"components/review/ThreadExcerpt.svelte": [".diff-content"],
		"lib/ui/Row.svelte": [".row-wrap-actions"],
	};

	it.each(components)(
		"%s writes a rule only for what a utility cannot say (docs/design-system.md, Primitives)",
		(file) => {
			expect(utilityRules(sourceOf(file))).toEqual(SETTLED[file] ?? []);
		},
	);

	it.each(callers)(
		"%s draws a control through a primitive from src/lib/ui, not a raw <button>, text field, role or <svelte:element> (docs/design-system.md, Primitives)",
		(file) => {
			expect(rawControls(sourceOf(file))).toEqual([]);
		},
	);

	it.each(callers)(
		"%s places and sizes a primitive's element but leaves how it looks to the primitive (docs/design-system.md, Primitives)",
		(file) => {
			expect(restyledPrimitives(sourceOf(file))).toEqual([]);
		},
	);

	it.each(stylesheets)(
		"%s styles a primitive's element only from a layer, under the primitive's utilities (docs/design-system.md, Primitives)",
		(file) => {
			expect(unlayeredRestyles(sourceOf(file))).toEqual([]);
		},
	);

	const DIFF_RAILS = [
		"inset 3px 0 var(--color-diff-add)",
		"inset 3px 0 var(--color-diff-delete)",
		"border-left-color var(--color-diff-add)",
		"border-left-color var(--color-diff-delete)",
	];

	it.each([...components, ...stylesheets])(
		"%s marks a state across the whole box, never with a rule that draws a bar along one edge (docs/design-system.md, Principles)",
		(file) => {
			const offences = oneEdgeRules(sourceOf(file)).filter(
				(offence) => !DIFF_RAILS.some((rail) => offence.startsWith(rail)),
			);

			expect(offences).toEqual([]);
		},
	);

	it.each(components)(
		"%s marks a state across the whole box, never with a class that draws a bar along one edge (docs/design-system.md, Principles)",
		(file) => {
			expect(oneEdgeClasses(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s rules a bar with a hairline, which takes no pixel of its height, and never with a border (docs/design-system.md, Tokens)",
		(file) => {
			expect(borderedBars(sourceOf(file))).toEqual([]);
		},
	);

	it.each([...components, ...stylesheets])(
		"%s rules a bar's rule with a hairline and never with a border (docs/design-system.md, Tokens)",
		(file) => {
			expect(borderedBarRules(stylesOf(file))).toEqual([]);
		},
	);

	it.each([
		...components,
		...stylesheets.filter((file) => file !== "tokens.css"),
	])(
		"%s names a length of its own from the tokens, or no guard sees the literal behind the name (docs/design-system.md, Tokens)",
		(file) => {
			expect(rawProperties(stylesOf(file))).toEqual([]);
		},
	);

	const ACCENT_AT_REST: Record<string, readonly string[]> = {
		"lib/ui/Button.svelte": [
			"<button> hover:bg-accent-strong",
			"<button> hover:bg-accent-bg-hover",
		],
		"lib/ui/Chip.svelte": ["<button> hover:bg-chip-accent-bg-hover"],
	};

	it.each([...components, ...stylesheets])(
		"%s writes no rule that paints hover or selection in the accent, only in neutral steps (docs/design-system.md, Principles)",
		(file) => {
			expect(accentStateRules(stylesOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s takes no class that paints hover or selection in the accent, only in neutral steps (docs/design-system.md, Principles)",
		(file) => {
			const allowed = ACCENT_AT_REST[file] ?? [];

			const offences = accentStateClasses(sourceOf(file)).filter(
				(offence) => !allowed.some((own) => offence.startsWith(own)),
			);

			expect(offences).toEqual([]);
		},
	);

	it.each(components)(
		"%s draws an icon from lucide, never a symbol typed as text (docs/design-system.md, Principles)",
		(file) => {
			expect(typedSymbols(sourceOf(file))).toEqual([]);
		},
	);

	it("colors a thread's state through threadToneColor, never by naming the state's token (docs/design-system.md, Tokens)", () => {
		const naming = components.filter((file) =>
			/-thread-(?:open|addressed|done|dismissed|stale)\b/.test(sourceOf(file)),
		);

		expect(naming).toEqual([]);
	});

	const OFF_SCALE_ROLES: Record<string, readonly string[]> = {
		// The graph's ref pill sets its label at the caption step and lays out
		// its width from ICON_WIDTH in src/lib/graph/graph-constants.ts, so its glyph
		// moves with that layout, not with the scale.
		"components/graph/RefPillFullName.svelte": ["<RefIcon size={10}>"],
		"components/graph/RefPillList.svelte": ["<RefIcon size={10}>"],
	};

	it.each(components)(
		"%s draws its glyphs at 12, 14 or 16 with lucide's own stroke (docs/design-system.md, Principles)",
		(file) => {
			const allowed = OFF_SCALE_ROLES[file] ?? [];

			const offences = offScaleGlyphs(sourceOf(file)).filter(
				(offence) => !allowed.some((role) => offence.startsWith(role)),
			);

			expect(offences).toEqual([]);
		},
	);

	it.each(components)(
		"%s leaves a glyph's size to the control, chip or pill that holds it, and names one everywhere else (docs/design-system.md, Principles)",
		(file) => {
			const source = sourceOf(file);

			expect(sizedInsideTheirOwner(source)).toEqual([]);
			expect(unsizedGlyphs(source)).toEqual([]);
		},
	);

	it.each(components.filter((file) => file !== "lib/ui/ShowMore.svelte"))(
		"%s offers the rest of what it cuts through ShowMore (docs/design-system.md, Primitives)",
		(file) => {
			expect(handDrawnShowMore(sourceOf(file))).toEqual([]);
		},
	);

	const ON_THE_REVIEW_PAGES_INSET: Record<string, readonly string[]> = {
		"components/review/ReviewBranchSection.svelte": ["<header> px-4"],
		"components/review/ReviewHeader.svelte": ["<header> px-4"],
	};

	it.each(callers)(
		"%s heads a pane through PaneBar rather than setting a bar's insets itself (docs/design-system.md, Primitives)",
		(file) => {
			const allowed = ON_THE_REVIEW_PAGES_INSET[file] ?? [];

			const offences = handSetBars(sourceOf(file)).filter(
				(offence) => !allowed.some((own) => offence.startsWith(own)),
			);

			expect(offences).toEqual([]);
		},
	);

	it.each(components.filter((file) => file !== "lib/ui/Banner.svelte"))(
		"%s tints a strip through Banner rather than painting one itself (docs/design-system.md, Primitives)",
		(file) => {
			expect(handDrawnBanners(sourceOf(file))).toEqual([]);
		},
	);

	it.each(
		components.filter(
			(file) =>
				file !== "lib/ui/CancelConfirm.svelte" &&
				file !== "components/review/CommentEditorActions.svelte",
		),
	)(
		"%s pairs a Cancel with the action it calls off through CancelConfirm (docs/design-system.md, Primitives)",
		(file) => {
			expect(handPlacedCancels(sourceOf(file))).toEqual([]);
		},
	);

	it.each(callers)(
		"%s takes a surface that floats from Popover rather than raising one itself (docs/design-system.md, Primitives)",
		(file) => {
			expect(raisedShadows(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s leads a fold with FoldChevron rather than swapping chevrons itself (docs/design-system.md, Principles)",
		(file) => {
			expect(handDrawnFolds(sourceOf(file))).toEqual([]);
		},
	);

	it.each([...components, ...stylesheets.filter((file) => file !== "app.css")])(
		"%s turns the app's spinner rather than keying a spin of its own (docs/design-system.md, Principles)",
		(file) => {
			expect(spinningKeyframes(stylesOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s holds a running button with busy rather than swapping its label (docs/design-system.md, Principles)",
		(file) => {
			expect(underWayLabels(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s holds a control other work keeps from being pressed rather than disabling it (docs/design-system.md, Primitives)",
		(file) => {
			expect(greyedByWork(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s greys a disabled control rather than fading it (docs/design-system.md, Principles)",
		(file) => {
			expect(disabledFades(sourceOf(file))).toEqual([]);
		},
	);

	const KEPT_FROM_THE_RESET: Record<string, readonly string[]> = {
		"lib/ui/Disclosure.svelte": ["list-none"],
	};

	it.each(components)(
		"%s sets no margin, padding, border or list marker to the nothing the reset leaves (docs/design-system.md, Tokens)",
		(file) => {
			const kept = KEPT_FROM_THE_RESET[file] ?? [];

			expect(
				resetRepeats(sourceOf(file)).filter((word) => !kept.includes(word)),
			).toEqual([]);
		},
	);

	it.each(callers)(
		"%s keeps the disabled color for a disabled control (docs/design-system.md, Principles)",
		(file) => {
			expect(disabledText(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s names each widget a screen reader announces by its name (docs/design-system.md, Guards)",
		(file) => {
			expect(unnamedWidgets(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s keeps a status region mounted from before it has something to say, or a screen reader never reads it (docs/design-system.md, Guards)",
		(file) => {
			expect(lateStatusRegions(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s closes what it opens through dismissible and hears no press on the whole page (docs/design-system.md, Guards)",
		(file) => {
			expect(windowPresses(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s says it in the app's tooltip and never in the browser's (docs/design-system.md, Tooltips)",
		(file) => {
			expect(nativeTitles(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s hangs a tooltip on an element that has a box, or it opens in the window's corner (docs/design-system.md, Tooltips)",
		(file) => {
			expect(boxlessTooltips(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s shows a tooltip that repeats its element's words only while they are cut (docs/design-system.md, Tooltips)",
		(file) => {
			expect(repeatingTooltips(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s leaves a field's caret in its text color, which marks the focus without the accent (docs/design-system.md, Principles)",
		(file) => {
			expect(caretColors(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s cuts text a user can select with a clip, which a selection cannot scroll out of view (docs/design-system.md, Guards)",
		(file) => {
			expect(scrollingCuts(sourceOf(file))).toEqual([]);
		},
	);

	it.each([...components, ...stylesheets])(
		"%s positions each scroller it makes, so what is placed in it cannot stretch the view around it (docs/design-system.md, Guards)",
		(file) => {
			expect(looseScrollers(stylesOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s focuses a list without scrolling it, or the list jumps from under the pointer that pressed a row (docs/design-system.md, Guards)",
		(file) => {
			expect(scrollingListFocus(sourceOf(file))).toEqual([]);
		},
	);

	it.each([...components, ...stylesheets])(
		"%s cuts text at its start with cut-front alone, or WebKit draws the ellipsis over the letters (docs/design-system.md, Guards)",
		(file) => {
			expect(strayFrontCuts(stylesOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s leaves the text of a cut-front in no element that isolates it, or WebKit draws the ellipsis over the letters (docs/design-system.md, Guards)",
		(file) => {
			expect(isolatedFrontCuts(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s draws nothing inside a foreignObject that WebKit paints in a layer of its own, which a page zoom moves off its box",
		(file) => {
			expect(layeredInForeignObjects(join(root, file))).toEqual([]);
		},
	);

	it.each(components)(
		"%s holds still for a user who asked for less motion (docs/design-system.md, Tokens)",
		(file) => {
			const source = sourceOf(file);

			expect(ungatedTransitions(source)).toEqual([]);
			expect(movesWithoutReducedForm(stylesOf(file))).toBe(false);
		},
	);

	it.each(stylesheets)(
		"%s holds still for a user who asked for less motion (docs/design-system.md, Tokens)",
		(file) => {
			expect(movesWithoutReducedForm(stylesOf(file))).toBe(false);
		},
	);

	it.each(components)(
		"%s declares with let only what it assigns, so a prop cannot part from what its parent passes",
		(file) => {
			expect(unchangedLets(sourceOf(file))).toEqual([]);
		},
	);

	it.each(components)("%s attaches to its elements with {@attach}", (file) => {
		expect(actions(sourceOf(file))).toEqual([]);
	});
});
