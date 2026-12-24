<script lang="ts" module>
export type DialogSize = "sm" | "md";
export type DialogVariant = "modal" | "anchored" | "palette" | "window";
</script>

<script lang="ts">
import X from "@lucide/svelte/icons/x";
import type { Snippet } from "svelte";
import type { HTMLDialogAttributes } from "svelte/elements";
import Button from "./Button.svelte";

interface Common
	extends Omit<HTMLDialogAttributes, "class" | "style" | "open"> {
	/** The heading the dialog is named by for assistive tech. */
	readonly title: string;
	readonly children: Snippet;
}

interface Modal extends Common {
	/** Centred over the app, which turns inert behind it. */
	readonly variant?: "modal";
	/** How wide the box may grow before its content wraps. */
	readonly size?: DialogSize;
	readonly onclose?: never;
	readonly sidebar?: never;
}

interface Anchored extends Omit<Common, "oncancel"> {
	/** Fills the width of the box its caller places; what is around it stays live. */
	readonly variant: "anchored";
	readonly size?: never;
	readonly onclose?: never;
	readonly sidebar?: never;
}

interface Palette extends Common {
	readonly variant: "palette";
	readonly size?: never;
	readonly onclose?: never;
	readonly sidebar?: never;
}

interface Window extends Omit<Common, "oncancel"> {
	/** One size whatever it holds, centred over the app, which turns inert
	 *  behind it, with a title bar that closes it. */
	readonly variant: "window";
	readonly size?: never;
	/** Asks to close it, from the title bar's button or from Escape. */
	onclose(): void;
	/** A column at its leading edge, as a window's list of sections. */
	readonly sidebar?: Snippet;
}

type Props = Modal | Anchored | Palette | Window;

let {
	title,
	size = "sm",
	variant = "modal",
	onclose,
	sidebar,
	children,
	...rest
}: Props = $props();

/** Escape on a window asks its caller to close it, which takes it down. */
function cancelled(event: Event) {
	if (!onclose) return;

	event.preventDefault();
	onclose();
}

let el: HTMLDialogElement | undefined = $state();

/** Whether the press under way began on the backdrop, so a press that began
 *  in the box and was let go outside it dismisses nothing. */
let pressedBackdrop = false;

function onBackdrop(event: MouseEvent): boolean {
	if (!el || event.target !== el) return false;

	const box = el.getBoundingClientRect();
	return (
		event.clientX < box.left ||
		event.clientX > box.right ||
		event.clientY < box.top ||
		event.clientY > box.bottom
	);
}

function pressed(event: PointerEvent) {
	pressedBackdrop = onBackdrop(event);
}

/** A press on the backdrop around a palette cancels it, as Escape does from
 *  the keyboard. WebKit has no closedby, so the press is read here. */
function released(event: PointerEvent) {
	const dismissed = pressedBackdrop && onBackdrop(event);
	pressedBackdrop = false;
	if (!dismissed) return;

	el?.dispatchEvent(new Event("cancel", { cancelable: true }));
}

const titleId = $props.id();

/* The box is no control. WebKit puts an open dialog in the Tab order, so its
   tabindex takes it out, and when it holds the focus itself, with nothing in
   it to take the focus, it draws no ring. */
const FRAME =
	"rounded border border-border text-text shadow-lg focus:outline-hidden";

const VARIANTS: Record<DialogVariant, string> = {
	modal:
		"fixed inset-0 m-auto h-fit w-fit p-4 bg-surface-raised backdrop:bg-backdrop",
	anchored: "static m-0 h-auto w-auto flex flex-col gap-3 p-4 bg-surface",
	palette:
		"palette keyed-list fixed inset-x-0 top-0 mx-auto flex flex-col overflow-hidden h-fit w-dialog-max p-0 bg-surface-raised backdrop:bg-backdrop",
	window:
		"window fixed inset-0 m-auto flex flex-col overflow-hidden p-0 bg-surface-raised backdrop:bg-backdrop",
};

const TITLE_BAR =
	"flex shrink-0 items-center gap-2 border-b border-border px-4 py-2";
const WINDOW_TITLE = "min-w-0 flex-1 text-body font-semibold";
const SIDEBAR =
	"sidebar flex shrink-0 flex-col overflow-y-auto border-r border-border bg-surface py-2";
const PANE = "flex min-w-0 flex-1 flex-col overflow-y-auto p-4";

const SIZES: Record<DialogSize, string> = {
	sm: "min-w-dialog-min max-w-dialog-max",
	md: "min-w-dialog-lg-min max-w-dialog-lg-max",
};

const TITLES: Record<"modal" | "anchored", string> = {
	modal: "text-body font-semibold mb-3",
	anchored: "text-callout leading-normal font-semibold text-text-muted",
};

$effect(() => {
	if (!el || el.open) return;
	if (variant === "anchored") el.show();
	else el.showModal();
	if (variant === "window") el.focus();
});
</script>

<!--
	The dialog is open for as long as it is mounted: a caller shows it with an
	{#if} and takes it down from the cancel or submit it reports.

	A modal is centred over the app and makes everything behind it inert. Escape
	reaches the caller as the element's own cancel event; a click on the backdrop
	closes nothing, except around a palette, where it reaches the caller as a
	cancel too. The fixed, inset, auto-margin box re-states the UA's modal
	centering, which the preflight margin reset removes.

	A window is a modal of one size whatever it shows, with a title bar that
	closes it and an optional sidebar; it takes the focus itself on opening, so
	no control in it opens with a focus ring.

	An anchored dialog is not modal: it takes the width of the box its caller
	places, and what is around it stays live. Escape raises no cancel on a
	dialog that is not modal, so the caller closes it from its own Escape.
-->
<dialog
	bind:this={el}
	class={[FRAME, VARIANTS[variant], variant === "modal" && SIZES[size]]}
	aria-labelledby={variant === "palette" ? undefined : titleId}
	aria-label={variant === "palette" ? title : undefined}
	oncancel={variant === "window" ? cancelled : undefined}
	onpointerdown={variant === "palette" ? pressed : undefined}
	onpointerup={variant === "palette" ? released : undefined}
	tabindex={-1}
	{...rest}
>
	{#if variant === "window"}
		<div class={TITLE_BAR}>
			<h2 id={titleId} class={WINDOW_TITLE}>{title}</h2>
			<Button
				variant="ghost"
				size="sm"
				icon
				aria-label="Close"
				onclick={onclose}
				><X size={14} /></Button
			>
		</div>
		<div class="flex min-h-0 flex-1">
			{#if sidebar}
				<div class={SIDEBAR}>{@render sidebar()}</div>
			{/if}
			<div class={PANE}>{@render children()}</div>
		</div>
	{:else}
		{#if variant !== "palette"}
			<h3 id={titleId} class={TITLES[variant]}>{title}</h3>
		{/if}
		{@render children()}
	{/if}
</dialog>

<style>
.palette {
	margin-top: var(--dialog-drop);
	max-width: 90vw;
	max-height: 60vh;
}

.window {
	width: var(--window-dialog-width);
	height: var(--window-dialog-height);
	max-width: 90vw;
	max-height: 90vh;
}

.sidebar {
	width: var(--window-sidebar-width);
}
</style>
